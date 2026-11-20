import com.sun.source.tree.*;
import com.sun.source.util.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import javax.tools.*;

/** 从冻结 Java AST 提取完整批处理进程场景；任何未知语句都会保留为未迁移。 */
public final class JavaCliCatalog {
    private static String name(MethodInvocationTree call) {
        Tree select=call.getMethodSelect();
        return select instanceof MemberSelectTree?((MemberSelectTree)select).getIdentifier().toString():select.toString();
    }
    private static Object value(Tree tree,Map<String,Object> variables) {
        if(tree instanceof LiteralTree)return ((LiteralTree)tree).getValue();
        if(tree instanceof IdentifierTree)return variables.get(tree.toString());
        if(tree instanceof BinaryTree && tree.getKind()==Tree.Kind.PLUS) {
            BinaryTree b=(BinaryTree)tree;Object a=value(b.getLeftOperand(),variables),c=value(b.getRightOperand(),variables);
            if(a instanceof String && c instanceof String)return (String)a+(String)c;
        }
        if(tree instanceof MethodInvocationTree) {
            MethodInvocationTree call=(MethodInvocationTree)tree;
            if(name(call).equals("toString") && call.getArguments().isEmpty() && call.getMethodSelect() instanceof MemberSelectTree)
                return value(((MemberSelectTree)call.getMethodSelect()).getExpression(),variables);
        }
        throw new IllegalArgumentException("Unknown constant: "+tree);
    }
    private static Map<String,Object> execution(MethodInvocationTree call,Map<String,Object> variables,String expected) {
        List<? extends ExpressionTree> args=call.getArguments();
        int start=name(call).equals("executeWithInput")?3:1;
        if(!name(call).equals("execute") && !name(call).equals("executeWithInput"))throw new IllegalArgumentException("Unknown process helper");
        Map<String,Object> result=new LinkedHashMap<>();
        result.put("status",value(args.get(0),variables));
        result.put("input",start==3?value(args.get(1),variables):"");
        result.put("errors",start==3?value(args.get(2),variables):"");
        result.put("output",expected);
        List<Object> arguments=new ArrayList<>();for(int i=start;i<args.size();i++)arguments.add(value(args.get(i),variables));
        result.put("arguments",arguments);result.put("stderr_contains",new ArrayList<>());result.put("absent",new ArrayList<>());
        return result;
    }
    private static Map<String,Object> method(MethodTree method) {
        Map<String,Object> variables=new HashMap<>(),files=new LinkedHashMap<>();
        List<Map<String,Object>> runs=new ArrayList<>();
        for(StatementTree statement:method.getBody().getStatements()) {
            if(statement instanceof VariableTree) {
                VariableTree variable=(VariableTree)statement;Tree init=variable.getInitializer();Object v;
                if(init instanceof MethodInvocationTree && name((MethodInvocationTree)init).equals("source")) {
                    List<? extends ExpressionTree> args=((MethodInvocationTree)init).getArguments();
                    String filename=(String)value(args.get(0),variables),text=(String)value(args.get(1),variables);
                    if(files.put(filename,text)!=null)throw new IllegalArgumentException("Duplicate fixture");
                    v="$file:"+filename;
                } else v=value(init,variables);
                variables.put(variable.getName().toString(),v);
            } else if(statement instanceof ExpressionStatementTree && ((ExpressionStatementTree)statement).getExpression() instanceof MethodInvocationTree) {
                MethodInvocationTree call=(MethodInvocationTree)((ExpressionStatementTree)statement).getExpression();
                List<? extends ExpressionTree> args=call.getArguments();
                if(name(call).equals("assertEquals") && args.size()==2 && args.get(1) instanceof MethodInvocationTree) {
                    runs.add(execution((MethodInvocationTree)args.get(1),variables,(String)value(args.get(0),variables)));
                } else if(name(call).equals("assertTrue") && args.size()==1 && args.get(0) instanceof MethodInvocationTree && !runs.isEmpty()) {
                    MethodInvocationTree predicate=(MethodInvocationTree)args.get(0);
                    if(!name(predicate).equals("contains") || !predicate.getMethodSelect().toString().startsWith("Files.readString(directory.resolve(\"stderr.txt\"))"))throw new IllegalArgumentException("Unknown diagnostic check");
                    ((List<Object>)runs.get(runs.size()-1).get("stderr_contains")).add(value(predicate.getArguments().get(0),variables));
                } else if(name(call).equals("assertFalse") && args.size()==1 && args.get(0) instanceof MethodInvocationTree && !runs.isEmpty()) {
                    MethodInvocationTree exists=(MethodInvocationTree)args.get(0);
                    if(!exists.getMethodSelect().toString().equals("Files.exists") || exists.getArguments().size()!=1 || !(exists.getArguments().get(0) instanceof MethodInvocationTree))throw new IllegalArgumentException("Unknown filesystem check");
                    MethodInvocationTree resolve=(MethodInvocationTree)exists.getArguments().get(0);
                    if(!resolve.getMethodSelect().toString().equals("directory.resolve"))throw new IllegalArgumentException("Unknown fixture path");
                    ((List<Object>)runs.get(runs.size()-1).get("absent")).add(value(resolve.getArguments().get(0),variables));
                } else throw new IllegalArgumentException("Unknown assertion: "+call);
            } else throw new IllegalArgumentException("Unknown statement");
        }
        if(runs.isEmpty())throw new IllegalArgumentException("No process assertions");
        Map<String,Object> result=new LinkedHashMap<>();result.put("method","PackagedCliIT#"+method.getName());result.put("files",files);result.put("runs",runs);return result;
    }
    private static String json(Object value) {
        if(value instanceof Map) {StringJoiner out=new StringJoiner(",","{","}");((Map<?,?>)value).forEach((k,v)->out.add(json(k)+":"+json(v)));return out.toString();}
        if(value instanceof Iterable) {StringJoiner out=new StringJoiner(",","[","]");for(Object v:(Iterable<?>)value)out.add(json(v));return out.toString();}
        if(value instanceof Number || value instanceof Boolean)return value.toString();
        StringBuilder out=new StringBuilder("\"");for(char c:value.toString().toCharArray()) {if(c=='"'||c=='\\')out.append('\\').append(c);else if(c<32||Character.isSurrogate(c))out.append(String.format("\\u%04x",(int)c));else out.append(c);}return out.append('"').toString();
    }
    public static void main(String[] args)throws Exception {
        Path path=Path.of(args[0]);JavaCompiler compiler=ToolProvider.getSystemJavaCompiler();List<Object> methods=new ArrayList<>(),unported=new ArrayList<>();
        try(StandardJavaFileManager manager=compiler.getStandardFileManager(null,null,StandardCharsets.UTF_8)) {
            JavacTask task=(JavacTask)compiler.getTask(null,manager,null,List.of("-proc:none"),null,manager.getJavaFileObjects(path));
            for(CompilationUnitTree unit:task.parse())for(Tree type:unit.getTypeDecls())if(type instanceof ClassTree)for(Tree member:((ClassTree)type).getMembers())if(member instanceof MethodTree) {
                MethodTree method=(MethodTree)member;if(method.getBody()==null||method.getModifiers().getAnnotations().stream().noneMatch(a->a.getAnnotationType().toString().equals("Test")))continue;
                try {methods.add(method(method));}catch(IllegalArgumentException unsupported) {unported.add(method.getName()+": "+unsupported.getMessage());}
            }
        }
        Map<String,Object> result=new LinkedHashMap<>();result.put("methods",methods);result.put("unported",unported);System.out.println(json(result));
    }
}
