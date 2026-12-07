import com.sun.source.tree.*;
import com.sun.source.util.*;
import java.io.IOException;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.security.MessageDigest;
import java.util.*;
import javax.tools.*;

/** 使用真正的 Java AST；无法保持语义的断言保留原文，禁止推测后计为已迁移。 */
public final class JavaTestCatalog {
    private final Path root;
    private final List<Object> methods = new ArrayList<>();
    private final List<Object> cases = new ArrayList<>();
    private final List<Object> files = new ArrayList<>();
    private Trees trees;
    private static Map<String,MethodTree> constantHelpers=Map.of();
    private static Map<String,Object> constantFields=Map.of();
    private static int constantDepth;
    private static final class SchemeString {
        final String text;
        SchemeString(String text){this.text=text;}
        public String toString(){StringBuilder b=new StringBuilder("\"");for(int cp:text.codePoints().toArray()){switch(cp){case '"':b.append("\\\"");break;case '\\':b.append("\\\\");break;case '\n':b.append("\\n");break;case '\r':b.append("\\r");break;case '\t':b.append("\\t");break;default:if(cp<32||cp==127)b.append("\\x").append(Integer.toHexString(cp)).append(';');else b.appendCodePoint(cp);}}return b.append('"').toString();}
    }

    private JavaTestCatalog(Path root) { this.root=root; }
    private static Map<String,Object> map(Object... fields) {
        Map<String,Object> result=new LinkedHashMap<>();
        for(int i=0;i<fields.length;i+=2)result.put((String)fields[i],fields[i+1]);
        return result;
    }
    private static String name(MethodInvocationTree call) {
        ExpressionTree select=call.getMethodSelect();
        return select instanceof MemberSelectTree ? ((MemberSelectTree)select).getIdentifier().toString() : select.toString();
    }
    private static Object constant(Tree tree,Map<String,Object> values) {
        if(constantDepth>=64)return null;
        constantDepth++;
        try { return constantValue(tree,values); } finally { constantDepth--; }
    }
    private static Object constantValue(Tree tree,Map<String,Object> values) {
        if(tree instanceof LiteralTree)return ((LiteralTree)tree).getValue();
        if(tree instanceof ParenthesizedTree)return constant(((ParenthesizedTree)tree).getExpression(),values);
        if(tree instanceof IdentifierTree)return values.get(tree.toString());
        if(tree instanceof MemberSelectTree) {
            switch(tree.toString()) {
                case "Math.PI":return Math.PI;
                case "Double.POSITIVE_INFINITY":return Double.POSITIVE_INFINITY;
                case "Double.NEGATIVE_INFINITY":return Double.NEGATIVE_INFINITY;
                case "Double.NaN":return Double.NaN;
                case "Double.MIN_VALUE":return Double.MIN_VALUE;
                case "Double.MIN_NORMAL":return Double.MIN_NORMAL;
                case "Double.MAX_VALUE":return Double.MAX_VALUE;
                case "Float.MIN_VALUE":return Float.MIN_VALUE;
                case "Float.MIN_NORMAL":return Float.MIN_NORMAL;
                case "Float.MAX_VALUE":return Float.MAX_VALUE;
                case "BigInteger.ZERO": return BigInteger.ZERO;
                case "BigInteger.ONE": return BigInteger.ONE;
                case "BigInteger.TWO": return BigInteger.TWO;
                case "BigInteger.TEN": return BigInteger.TEN;
                case "Boolean.TRUE":return true;
                case "Boolean.FALSE":return false;
                default:return values.get(tree.toString());
            }
        }
        if(tree instanceof BinaryTree) {
            BinaryTree binary=(BinaryTree)tree;Object a=constant(binary.getLeftOperand(),values),b=constant(binary.getRightOperand(),values);
            if(tree.getKind()==Tree.Kind.PLUS&&a!=null&&b!=null&&(a instanceof String||b instanceof String))return a.toString()+b;
            if(a instanceof Number&&b instanceof Number) {
                Number x=(Number)a,y=(Number)b;
                if(a instanceof Double||a instanceof Float||b instanceof Double||b instanceof Float) {
                    switch(tree.getKind()) {case PLUS:return x.doubleValue()+y.doubleValue();case MINUS:return x.doubleValue()-y.doubleValue();case MULTIPLY:return x.doubleValue()*y.doubleValue();case DIVIDE:return x.doubleValue()/y.doubleValue();case GREATER_THAN:return x.doubleValue()>y.doubleValue();case LESS_THAN:return x.doubleValue()<y.doubleValue();default:break;}
                } else {
                    switch(tree.getKind()) {case PLUS:return x.longValue()+y.longValue();case MINUS:return x.longValue()-y.longValue();case MULTIPLY:return x.longValue()*y.longValue();case DIVIDE:if(y.longValue()!=0)return x.longValue()/y.longValue();break;case GREATER_THAN:return x.longValue()>y.longValue();case LESS_THAN:return x.longValue()<y.longValue();default:break;}
                }
            }
        }
        if(tree instanceof ConditionalExpressionTree) {ConditionalExpressionTree c=(ConditionalExpressionTree)tree;Object condition=constant(c.getCondition(),values);if(condition instanceof Boolean)return constant((Boolean)condition?c.getTrueExpression():c.getFalseExpression(),values);}
        if(tree instanceof UnaryTree&&tree.getKind()==Tree.Kind.UNARY_MINUS){Object n=constant(((UnaryTree)tree).getExpression(),values);if(n instanceof Double||n instanceof Float)return -((Number)n).doubleValue();if(n instanceof Number)return -((Number)n).longValue();}
        if(tree instanceof NewClassTree){NewClassTree n=(NewClassTree)tree;if(n.getIdentifier().toString().equals("BigInteger")&&n.getArguments().size()==1){Object v=constant(n.getArguments().get(0),values);if(v instanceof String)return new BigInteger((String)v);}if(n.getIdentifier().toString().equals("Value.Str")&&n.getArguments().size()==2){Object v=constant(n.getArguments().get(0),values),mutable=constant(n.getArguments().get(1),values);if(v instanceof String&&mutable instanceof Boolean&&validUnicode((String)v))return new SchemeString((String)v);}}
        if(tree instanceof NewArrayTree) {
            List<? extends ExpressionTree> items=((NewArrayTree)tree).getInitializers();
            if(items==null)return null;
            List<Object> result=new ArrayList<>();for(Tree item:items){Object value=constant(item,values);if(value==null)return null;result.add(value);}return result;
        }
        if(tree instanceof MethodInvocationTree){
            MethodInvocationTree call=(MethodInvocationTree)tree;List<? extends ExpressionTree> args=call.getArguments();
            if(call.getMethodSelect() instanceof IdentifierTree) {
                MethodTree helper=constantHelpers.get(name(call));
                if(helper!=null&&helper.getBody()!=null&&helper.getParameters().size()==args.size()) {
                    Map<String,Object> nested=new HashMap<>(constantFields);
                    boolean known=true;
                    for(int i=0;i<args.size();i++){Object v=constant(args.get(i),values);if(v==null){known=false;break;}nested.put(helper.getParameters().get(i).getName().toString(),v);}
                    if(known)for(StatementTree statement:helper.getBody().getStatements()) {
                        if(statement instanceof VariableTree) {VariableTree v=(VariableTree)statement;Object c=constant(v.getInitializer(),nested);if(c==null)break;nested.put(v.getName().toString(),c);}
                        else if(statement instanceof ReturnTree)return constant(((ReturnTree)statement).getExpression(),nested);
                        else break;
                    }
                }
            }
            if(call.getMethodSelect().toString().matches("(?:StrictMath|Math)\\..*")) {
                List<Object> numbers=new ArrayList<>();for(Tree arg:args){Object value=constant(arg,values);if(!(value instanceof Number))return null;numbers.add(value);}
                double x=numbers.isEmpty()?0:((Number)numbers.get(0)).doubleValue();double y=numbers.size()<2?0:((Number)numbers.get(1)).doubleValue();
                switch(name(call)){case "sqrt":return StrictMath.sqrt(x);case "pow":return StrictMath.pow(x,y);case "exp":return StrictMath.exp(x);case "log":return StrictMath.log(x);case "sin":return StrictMath.sin(x);case "cos":return StrictMath.cos(x);case "atan2":return StrictMath.atan2(x,y);case "scalb":return Math.scalb(x,(int)y);case "ulp":return Math.ulp(x);default:return null;}
            }
            if(call.getMethodSelect().toString().matches("(?:java\\.util\\.)?List\\.of")) {
                List<Object> result=new ArrayList<>();for(Tree arg:args){Object value=constant(arg,values);if(value==null)return null;result.add(value);}return result;
            }
            if(call.getMethodSelect().toString().matches("(?:java\\.util\\.)?Map\\.of")&&args.size()%2==0) {
                Map<String,String> result=new LinkedHashMap<>();
                for(int i=0;i<args.size();i+=2) {
                    Object key=constant(args.get(i),values),value=constant(args.get(i+1),values);
                    if(!(key instanceof String)||!(value instanceof String))return null;
                    if(result.put((String)key,(String)value)!=null)return null;
                }
                return result;
            }
            if(call.getMethodSelect().toString().equals("BigInteger.valueOf")&&args.size()==1){Object v=constant(args.get(0),values);if(v instanceof Number)return BigInteger.valueOf(((Number)v).longValue());}
            if(call.getMethodSelect() instanceof MemberSelectTree){
                Object target=constant(((MemberSelectTree)call.getMethodSelect()).getExpression(),values);
                if(target instanceof SchemeString&&name(call).equals("toString")&&args.isEmpty())return target.toString();
                if(target instanceof String&&name(call).equals("equals")&&args.size()==1){Object other=constant(args.get(0),values);if(other instanceof String)return target.equals(other);}
                if(target instanceof String&&name(call).equals("startsWith")&&args.size()==1){Object prefix=constant(args.get(0),values);if(prefix instanceof String)return ((String)target).startsWith((String)prefix);}
                if(target instanceof String&&name(call).equals("repeat")&&args.size()==1){Object n=constant(args.get(0),values);if(n instanceof Number&&((Number)n).longValue()>=0&&((Number)n).longValue()<=1_000_000)return ((String)target).repeat(((Number)n).intValue());}
            }
        }
        return null;
    }
    private static final class Program {
        final String source; final String observation;
        Program(String source,String observation){this.source=source;this.observation=observation;}
    }
    private static final class Fixture {
        static final Fixture DEFAULT_ENGINE=new Fixture(List.of());
        final List<String> libraries;
        Fixture(List<String> libraries){this.libraries=List.copyOf(libraries);}
        String program(String source){return libraries.isEmpty()?source:String.join("\n",libraries)+"\n"+source;}
    }
    private static Object fixture(Tree tree,Map<String,Object> values) {
        if(tree instanceof IdentifierTree&&values.get(tree.toString()) instanceof Fixture)return values.get(tree.toString());
        if(tree instanceof MethodInvocationTree) {
            MethodInvocationTree call=(MethodInvocationTree)tree;
            MethodTree helper=constantHelpers.get(name(call));
            if(helper==null||helper.getBody()==null||helper.getParameters().size()!=call.getArguments().size())return null;
            List<? extends StatementTree> statements=helper.getBody().getStatements();
            if(statements.size()!=1||!(statements.get(0) instanceof ReturnTree))return null;
            Map<String,Object> nested=new HashMap<>(values);
            for(int i=0;i<call.getArguments().size();i++) {
                Object v=constant(call.getArguments().get(i),values);if(v==null)return null;
                nested.put(helper.getParameters().get(i).getName().toString(),v);
            }
            Tree result=((ReturnTree)statements.get(0)).getExpression();
            if(!(result instanceof NewClassTree))return null;
            return fixture(result,nested);
        }
        if(tree instanceof NewClassTree) {
            NewClassTree value=(NewClassTree)tree;
            if(!value.getIdentifier().toString().equals("Engine"))return null;
            if(value.getArguments().isEmpty())return Fixture.DEFAULT_ENGINE;
            if(value.getArguments().size()!=2)return null;
            Tree sink=value.getArguments().get(0);
            if(!(sink instanceof LambdaExpressionTree))return null;
            Tree body=((LambdaExpressionTree)sink).getBody();
            if(!(body instanceof BlockTree)||!((BlockTree)body).getStatements().isEmpty())return null;
            Object sources=constant(value.getArguments().get(1),values);
            if(!(sources instanceof Map))return null;
            List<String> libraries=new ArrayList<>();
            for(Object text:((Map<?,?>)sources).values()){if(!(text instanceof String))return null;libraries.add((String)text);}
            return new Fixture(libraries);
        }
        return null;
    }
    private static boolean validUnicode(String s){
        for(int i=0;i<s.length();i++){char c=s.charAt(i);if(Character.isHighSurrogate(c)){if(++i==s.length()||!Character.isLowSurrogate(s.charAt(i)))return false;}else if(Character.isLowSurrogate(c))return false;}return true;
    }
    private Program program(Tree tree,Map<String,Object> values,Map<String,MethodTree> helpers,int depth) {
        if(depth>12||tree==null)return null;
        if(tree instanceof IdentifierTree&&values.get(tree.toString()) instanceof Program)return (Program)values.get(tree.toString());
        if(tree instanceof ParenthesizedTree)return program(((ParenthesizedTree)tree).getExpression(),values,helpers,depth+1);
        if(tree instanceof TypeCastTree)return program(((TypeCastTree)tree).getExpression(),values,helpers,depth+1);
        if(tree instanceof MemberSelectTree){
            MemberSelectTree select=(MemberSelectTree)tree;
            if(select.getIdentifier().contentEquals("value")||select.getIdentifier().contentEquals("values"))return program(select.getExpression(),values,helpers,depth+1);
            if(select.getIdentifier().contentEquals("code")) {
                Program p=program(select.getExpression(),values,helpers,depth+1);
                return p!=null&&p.observation.equals("error_any")?new Program(p.source,"error"):null;
            }
            return null;
        }
        if(!(tree instanceof MethodInvocationTree))return null;
        MethodInvocationTree call=(MethodInvocationTree)tree;String name=name(call);List<? extends ExpressionTree> args=call.getArguments();
        if(name.equals("assertThrows")&&args.size()>=2&&args.get(0).toString().equals("Source.Error.class")&&args.get(1) instanceof LambdaExpressionTree) {
            Program p=program(((LambdaExpressionTree)args.get(1)).getBody(),values,helpers,depth+1);
            return p==null?null:new Program(p.source,"error_any");
        }
        if(call.getMethodSelect() instanceof MemberSelectTree){
            ExpressionTree target=((MemberSelectTree)call.getMethodSelect()).getExpression();
            Object engine=constant(target,values);if(!(engine instanceof Fixture))engine=fixture(target,values);
            if(name.equals("evaluate")&&engine instanceof Fixture&&args.size()==2){Object source=constant(args.get(1),values);return source instanceof String?new Program(((Fixture)engine).program((String)source),"write"):null;}
            if(args.isEmpty()&&(name.equals("toString")||name.equals("toJava")))return program(target,values,helpers,depth+1);
            if(args.isEmpty()&&name.equals("size")&&target instanceof MemberSelectTree&&((MemberSelectTree)target).getIdentifier().contentEquals("values")){
                Program result=program(((MemberSelectTree)target).getExpression(),values,helpers,depth+1);return result==null?null:new Program(result.source,"value_count");
            }
            if(call.getMethodSelect().toString().equals("Engine.write")&&args.size()==1)return program(args.get(0),values,helpers,depth+1);
            if(args.size()==1&&List.of("Primitives.real","ComplexNumbers.realPart","ComplexNumbers.imaginaryPart").contains(call.getMethodSelect().toString())) {
                Program p=program(args.get(0),values,helpers,depth+1);if(p==null)return null;
                return new Program(p.source,call.getMethodSelect().toString().equals("ComplexNumbers.realPart")?"real-part":call.getMethodSelect().toString().equals("ComplexNumbers.imaginaryPart")?"imag-part":p.observation);
            }
        }
        MethodTree helper=helpers.get(name);
        if(helper!=null&&helper.getParameters().size()==args.size()){
            Map<String,Object> nested=new HashMap<>(values);
            for(int i=0;i<args.size();i++){Object value=constant(args.get(i),values);if(value==null)return null;nested.put(helper.getParameters().get(i).getName().toString(),value);}
            List<? extends StatementTree> statements=helper.getBody()==null?List.of():helper.getBody().getStatements();
            if(statements.size()>1) {
                boolean pure=true;
                for(StatementTree statement:statements) {
                    if(statement instanceof VariableTree) {VariableTree v=(VariableTree)statement;Object c=constant(v.getInitializer(),nested);if(c==null)c=program(v.getInitializer(),nested,helpers,depth+1);if(c==null){pure=false;break;}nested.put(v.getName().toString(),c);}
                    else if(statement instanceof ReturnTree&&pure)return program(((ReturnTree)statement).getExpression(),nested,helpers,depth+1);
                    else break;
                }
            }
            // 仅展开无副作用、单 return 的辅助方法。复杂 fixture 单独移植。
            if(statements.size()==1&&statements.get(0) instanceof ReturnTree)return program(((ReturnTree)statements.get(0)).getExpression(),nested,helpers,depth+1);
            if(statements.size()==1&&statements.get(0) instanceof TryTree) {
                TryTree attempt=(TryTree)statements.get(0);
                if(!attempt.getCatches().isEmpty()||attempt.getFinallyBlock()!=null)return null;
                for(Tree resource:attempt.getResources()) {
                    if(!(resource instanceof VariableTree))return null;
                    VariableTree variable=(VariableTree)resource;
                    Object engine=fixture(variable.getInitializer(),nested);
                    if(engine==null)return null;
                    nested.put(variable.getName().toString(),engine);
                }
                List<? extends StatementTree> body=attempt.getBlock().getStatements();
                if(body.size()==1&&body.get(0) instanceof ReturnTree)return program(((ReturnTree)body.get(0)).getExpression(),nested,helpers,depth+1);
            }
        }
        return null;
    }
    private Program thrown(Tree tree,Map<String,Object> values,Map<String,MethodTree> helpers){
        Program recorded=program(tree,values,helpers,0);
        if(recorded!=null&&recorded.observation.equals("error"))return recorded;
        if(!(tree instanceof MemberSelectTree)||!((MemberSelectTree)tree).getIdentifier().contentEquals("code"))return null;
        Tree expression=((MemberSelectTree)tree).getExpression();
        if(!(expression instanceof MethodInvocationTree))return null;MethodInvocationTree call=(MethodInvocationTree)expression;
        if(!name(call).equals("assertThrows")||call.getArguments().size()<2)return null;
        ExpressionTree lambda=call.getArguments().get(1);if(!(lambda instanceof LambdaExpressionTree))return null;
        return program(((LambdaExpressionTree)lambda).getBody(),values,helpers,0);
    }
    private Program errorHelper(MethodInvocationTree call,Map<String,Object> values,Map<String,MethodTree> helpers) {
        MethodTree helper=helpers.get(name(call));
        if(helper==null||helper.getBody()==null||helper.getParameters().size()!=call.getArguments().size())return null;
        Map<String,Object> nested=new HashMap<>(values);
        for(int i=0;i<call.getArguments().size();i++) {
            Object value=constant(call.getArguments().get(i),values);if(value==null)return null;
            nested.put(helper.getParameters().get(i).getName().toString(),value);
        }
        final List<Program> matches=new ArrayList<>();
        new TreeScanner<Void,Void>() {
            @Override public Void visitMethodInvocation(MethodInvocationTree assertion,Void ignored) {
                if(name(assertion).equals("assertEquals")&&assertion.getArguments().size()>=2) {
                    Program p=thrown(assertion.getArguments().get(1),nested,helpers);if(p!=null)matches.add(p);
                }
                return super.visitMethodInvocation(assertion,ignored);
            }
        }.scan(helper.getBody(),null);
        return matches.size()==1?matches.get(0):null;
    }
    private Map<String,Object> sample(MethodInvocationTree call,Map<String,Object> values,Map<String,MethodTree> helpers) {
        return sample(call,values,helpers,0);
    }
    private Map<String,Object> sample(MethodInvocationTree call,Map<String,Object> values,Map<String,MethodTree> helpers,int depth) {
        if(depth>16)return null;
        String called=name(call);List<? extends ExpressionTree> args=call.getArguments();Object expected=null;Program p=null;String mode=null;
        if(called.equals("assertEquals")&&args.size()>=2){
            expected=constant(args.get(0),values);p=thrown(args.get(1),values,helpers);
            if(p!=null){mode="error";}else{p=program(args.get(1),values,helpers,0);mode=p==null?null:p.observation;}
        }else if(called.equals("error")&&args.size()==2){expected=constant(args.get(0),values);p=errorHelper(call,values,helpers);if(p!=null)mode="error";}
        else if((called.equals("assertTrue")||called.equals("assertFalse"))&&!args.isEmpty()) {
            p=program(args.get(0),values,helpers,0);expected=called.equals("assertTrue");mode=p==null?null:p.observation;
        }
        else if(called.equals("assertSame")&&args.size()>=2&&List.of("Value.TRUE","Value.FALSE").contains(args.get(0).toString())) {
            p=program(args.get(1),values,helpers,0);
            expected=args.get(0).toString().equals("Value.TRUE");
            mode=p==null?null:p.observation;
        }
        else if(called.equals("assertThrows")) {
            p=program(call,values,helpers,0); expected=""; mode="error_any";
        }
        else if(called.equals("closeTo")&&args.size()==2&&helpers.containsKey(called)) {
            expected=constant(args.get(0),values);p=program(args.get(1),values,helpers,0);
            String body=helpers.get(called).getBody().toString();
            String tolerance=body.contains("4.0E-13")?"relative":body.contains("* 3")?"ulp3":"ulp2";
            if(p!=null)mode="float:"+p.observation+":"+tolerance;
        }
        else if(called.equals("components")&&args.size()==3&&helpers.containsKey(called)) {
            Object re=constant(args.get(0),values),im=constant(args.get(1),values);p=program(args.get(2),values,helpers,0);
            if(re instanceof Number&&im instanceof Number){expected=re+","+im;mode="components:relative";}
        }
        else if(called.equals("complex")&&args.size()==3&&helpers.containsKey(called)) {
            Object radius=constant(args.get(0),values),angle=constant(args.get(1),values);p=program(args.get(2),values,helpers,0);
            if(radius instanceof Number&&angle instanceof Number){double r=((Number)radius).doubleValue(),t=((Number)angle).doubleValue();expected=(r*StrictMath.cos(t))+","+(r*StrictMath.sin(t));mode="components:relative";}
        }
        if(p==null) {
            MethodTree helper=helpers.get(called);
            if(helper!=null&&helper.getBody()!=null&&helper.getParameters().size()==args.size()) {
                List<? extends StatementTree> body=helper.getBody().getStatements();
                if(body.size()==1&&body.get(0) instanceof ExpressionStatementTree) {
                    Tree expression=((ExpressionStatementTree)body.get(0)).getExpression();
                    if(expression instanceof MethodInvocationTree) {
                        Map<String,Object> nested=new HashMap<>(values);
                        for(int i=0;i<args.size();i++) {
                            Object value=constant(args.get(i),values);if(value==null)return null;
                            nested.put(helper.getParameters().get(i).getName().toString(),value);
                        }
                        return sample((MethodInvocationTree)expression,nested,helpers,depth+1);
                    }
                }
            }
        }
        if(p==null||expected==null||!validUnicode(p.source)||!validUnicode(expected.toString()))return null;
        String expectedText=expected instanceof Boolean?((Boolean)expected?"#t":"#f"):expected.toString();
        return map("program",p.source,"mode",mode,"expected",expectedText);
    }
    private void scan(CompilationUnitTree unit) throws IOException {
        Path path=Path.of(unit.getSourceFile().toUri());String relative=root.relativize(path).toString();
        String source=Files.readString(path);byte[] hash;
        try{hash=MessageDigest.getInstance("SHA-256").digest(Files.readAllBytes(path));}catch(Exception e){throw new IOException(e);}
        StringBuilder sha=new StringBuilder();for(byte b:hash)sha.append(String.format("%02x",b&255));
        files.add(map("path",relative,"sha256",sha.toString()));
        for(Tree declaration:unit.getTypeDecls()){
            if(!(declaration instanceof ClassTree))continue;ClassTree type=(ClassTree)declaration;
            Map<String,Object> fields=new HashMap<>();Map<String,MethodTree> helpers=new HashMap<>();
            constantHelpers=Map.of();constantFields=Map.of();
            for(Tree member:type.getMembers()){
                if(member instanceof VariableTree){VariableTree v=(VariableTree)member;Object c=constant(v.getInitializer(),fields);if(c!=null)fields.put(v.getName().toString(),c);}
                if(member instanceof MethodTree)helpers.put(((MethodTree)member).getName().toString(),(MethodTree)member);
            }
            constantHelpers=helpers;constantFields=fields;
            Set<String> assertionHelpers=new HashSet<>();
            boolean changed=true;
            while(changed){changed=false;for(var entry:helpers.entrySet()){
                if(assertionHelpers.contains(entry.getKey()))continue;
                final boolean[] found={false};
                new TreeScanner<Void,Void>(){@Override public Void visitMethodInvocation(MethodInvocationTree call,Void unused){if(name(call).startsWith("assert")||assertionHelpers.contains(name(call)))found[0]=true;return super.visitMethodInvocation(call,unused);}}.scan(entry.getValue().getBody(),null);
                if(found[0]){assertionHelpers.add(entry.getKey());changed=true;}
            }}
            for(Tree member:type.getMembers()){
                if(!(member instanceof MethodTree))continue;MethodTree method=(MethodTree)member;
                boolean test=method.getModifiers().getAnnotations().stream().anyMatch(a->a.getAnnotationType().toString().matches("(?:.*\\.)?(Test|ParameterizedTest|TestFactory|RepeatedTest)"));
                if(!test)continue;
                String id=type.getSimpleName()+"#"+method.getName();long start=trees.getSourcePositions().getStartPosition(unit,method),end=trees.getSourcePositions().getEndPosition(unit,method);
                Map<String,Object> record=map("id",id,"file",relative,"line",unit.getLineMap().getLineNumber(start),"source",source.substring((int)start,(int)end),"assertions",new ArrayList<Object>());
                methods.add(record);List<Object> assertions=(List<Object>)record.get("assertions");
                new TreeScanner<Void,Void>(){
                    final Map<String,Object> values=new HashMap<>(fields);
                    final Map<String,Tree> initializers=new LinkedHashMap<>();
                    final Map<String,List<?>> alternatives=new LinkedHashMap<>();
                    int ordinal;
                    @Override public Void visitEnhancedForLoop(EnhancedForLoopTree loop,Void ignored) {
                        Object items=constant(loop.getExpression(),values);
                        if(!(items instanceof List)||((List<?>)items).size()>1000)return super.visitEnhancedForLoop(loop,ignored);
                        String variable=loop.getVariable().getName().toString();
                        List<?> previous=alternatives.put(variable,(List<?>)items);
                        scan(loop.getStatement(),ignored);
                        if(previous==null)alternatives.remove(variable);else alternatives.put(variable,previous);
                        return null;
                    }
                    @Override public Void visitVariable(VariableTree variable,Void ignored){if(variable.getInitializer()!=null)initializers.put(variable.getName().toString(),variable.getInitializer());Object c=constant(variable.getInitializer(),values);if(c==null)c=program(variable.getInitializer(),values,helpers,0);if(c==null)c=fixture(variable.getInitializer(),values);if(c!=null)values.put(variable.getName().toString(),c);return super.visitVariable(variable,ignored);}
                    @Override public Void visitAssignment(AssignmentTree assignment,Void ignored){values.remove(assignment.getVariable().toString());initializers.put(assignment.getVariable().toString(),assignment.getExpression());return super.visitAssignment(assignment,ignored);}
                    @Override public Void visitMethodInvocation(MethodInvocationTree call,Void ignored){
                        String called=name(call);
                        if(called.startsWith("assert")||called.equals("error")||assertionHelpers.contains(called)){
                            String aid=id+"/"+(++ordinal);long at=trees.getSourcePositions().getStartPosition(unit,call);
                            Map<String,Object> assertion=map("id",aid,"line",unit.getLineMap().getLineNumber(at),"operation",called,"source",call.toString(),"status","待等价迁移");assertions.add(assertion);
                            List<Map<String,Object>> contexts=new ArrayList<>();contexts.add(new HashMap<>(values));
                            for(var alternative:alternatives.entrySet()) {
                                List<Map<String,Object>> expanded=new ArrayList<>();
                                for(var context:contexts)for(Object value:alternative.getValue()){Map<String,Object> next=new HashMap<>(context);next.put(alternative.getKey(),value);expanded.add(next);}
                                contexts=expanded;
                            }
                            List<Object> samples=new ArrayList<>();boolean complete=!contexts.isEmpty();
                            for(var context:contexts){
                                for(var binding:initializers.entrySet()) {
                                    Object value=constant(binding.getValue(),context);if(value==null)value=program(binding.getValue(),context,helpers,0);
                                    if(value==null)value=fixture(binding.getValue(),context);
                                    if(value!=null)context.put(binding.getKey(),value);
                                }
                                Map<String,Object> result=sample(call,context,helpers);if(result==null){complete=false;break;}samples.add(result);
                            }
                            if(complete){
                                Map<String,Object> c=map("id",aid,"method",id,"file",relative,"line",unit.getLineMap().getLineNumber(at));
                                c.putAll((Map<String,Object>)samples.get(0));if(!alternatives.isEmpty())c.put("samples",samples);
                                cases.add(c);assertion.put("status","已生成Rust断言，待执行验收");assertion.put("case",aid);
                            }
                        }
                        return super.visitMethodInvocation(call,ignored);
                    }
                }.scan(method.getBody(),null);
            }
        }
    }
    private static String json(Object value){
        if(value==null)return "null";if(value instanceof Boolean||value instanceof Number)return value.toString();
        if(value instanceof Map){StringJoiner out=new StringJoiner(",","{","}");((Map<?,?>)value).forEach((k,v)->out.add(json(k.toString())+":"+json(v)));return out.toString();}
        if(value instanceof Iterable){StringJoiner out=new StringJoiner(",","[","]");for(Object x:(Iterable<?>)value)out.add(json(x));return out.toString();}
        StringBuilder out=new StringBuilder("\"");for(int i=0;i<value.toString().length();i++){char c=value.toString().charAt(i);if(c=='"'||c=='\\')out.append('\\').append(c);else if(c<32||Character.isSurrogate(c))out.append(String.format("\\u%04x",(int)c));else out.append(c);}return out.append('"').toString();
    }
    public static void main(String[] args)throws Exception{
        Path root=Path.of(args[0]).toAbsolutePath().normalize();List<Path> paths=new ArrayList<>();
        List<String> modules = args.length == 1 ? List.of("core", "cli")
                : Arrays.asList(args).subList(1, args.length);
        for (String module : modules) {
            if (!module.matches("[a-z][a-z0-9-]*")) throw new IllegalArgumentException("Invalid module name");
            try (var stream = Files.walk(root.resolve(module + "/src/test"))) {
                stream.filter(p -> p.toString().endsWith(".java")).sorted().forEach(paths::add);
            }
        }
        JavaCompiler compiler=ToolProvider.getSystemJavaCompiler();
        try(StandardJavaFileManager manager=compiler.getStandardFileManager(null,null,StandardCharsets.UTF_8)){
            JavacTask task=(JavacTask)compiler.getTask(null,manager,null,List.of("-proc:none"),null,manager.getJavaFileObjectsFromPaths(paths));
            JavaTestCatalog catalog=new JavaTestCatalog(root);catalog.trees=Trees.instance(task);for(CompilationUnitTree unit:task.parse())catalog.scan(unit);
            Properties exports=new Properties();
            Path exportFile=root.resolve("core/src/main/resources/parrot/lang/scheme/libraries.properties");
            try(var reader=Files.newBufferedReader(exportFile,StandardCharsets.UTF_8)){exports.load(reader);}
            Map<String,Object> libraries=new TreeMap<>();
            for(String key:exports.stringPropertyNames()) {
                int dot=key.lastIndexOf('.');String library=key.substring(0,dot),kind=key.substring(dot+1);
                Map<String,Object> entry=(Map<String,Object>)libraries.computeIfAbsent(library,n->map());
                String contents=exports.getProperty(key).trim();entry.put(kind,contents.isEmpty()?List.of():List.of(contents.split("\\s+")));
            }
            System.out.println(json(map("schema_version",1,"parser","JDK JavacTask AST","files",catalog.files,"methods",catalog.methods,"cases",catalog.cases,"standard_libraries",libraries)));
        }
    }
}
