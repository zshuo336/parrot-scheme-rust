import com.ibm.icu.lang.UCharacter;
import com.ibm.icu.lang.UProperty;
import com.ibm.icu.text.Normalizer2;
import com.ibm.icu.text.CaseMap;
import java.io.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;

/** Generate immutable Unicode 15.1 tables. ICU is used only at generation time. */
public final class UnicodeDataGenerator {
    private static final ByteArrayOutputStream strings = new ByteArrayOutputStream();
    private static final Map<String,Integer> offsets = new HashMap<>();
    private static int text(String s, String original) throws IOException {
        if (s.equals(original)) return 0;
        Integer offset = offsets.get(s);
        if (offset != null) return offset;
        int next = strings.size(); offsets.put(s,next);
        strings.write(s.getBytes(StandardCharsets.UTF_8)); strings.write(0);
        return next;
    }
    private static int properties(int cp) {
        int flags=0;
        int[] props={UProperty.ALPHABETIC,UProperty.WHITE_SPACE,UProperty.UPPERCASE,UProperty.LOWERCASE,
            UProperty.CASED,UProperty.CASE_IGNORABLE,UProperty.EXTENDED_PICTOGRAPHIC};
        for (int i=0;i<props.length;i++) if(UCharacter.hasBinaryProperty(cp,props[i])) flags|=1<<i;
        if (UCharacter.getUnicodeNumericValue(cp)!=UCharacter.NO_NUMERIC_VALUE) flags|=128;
        return flags | UCharacter.getType(cp)<<8 | UCharacter.getCombiningClass(cp)<<16
            | UCharacter.getIntPropertyValue(cp,UProperty.WORD_BREAK)<<24;
    }
    public static void main(String[] args) throws Exception {
        if (!UCharacter.getUnicodeVersion().toString().equals("15.1.0.0")) throw new IllegalStateException("Unicode 15.1 required");
        strings.write(0);
        List<int[]> ranges=new ArrayList<>(),simple=new ArrayList<>(),full=new ArrayList<>(),pairs=new ArrayList<>();
        Normalizer2 nfd=Normalizer2.getNFDInstance(),nfkd=Normalizer2.getNFKDInstance(),nfc=Normalizer2.getNFCInstance();
        int start=0,previous=properties(0);
        for(int cp=0;cp<=0x10ffff;cp++) {
            int prop=properties(cp);
            if(prop!=previous) { ranges.add(new int[]{start,cp-1,previous}); start=cp;previous=prop; }
            if(cp>=0xd800&&cp<=0xdfff) continue;
            String s=new String(Character.toChars(cp));
            int upper=UCharacter.toUpperCase(cp),lower=UCharacter.toLowerCase(cp),title=UCharacter.toTitleCase(cp),fold=UCharacter.foldCase(cp,true);
            if(cp!=upper||cp!=lower||cp!=title||cp!=fold) simple.add(new int[]{cp,upper,lower,title,fold});
            int[] row={cp,text(UCharacter.toUpperCase(Locale.ROOT,s),s),text(UCharacter.toLowerCase(Locale.ROOT,s),s),
                text(CaseMap.toTitle().adjustToCased().apply(Locale.ROOT,null,s),s),text(UCharacter.foldCase(s,true),s),text(nfd.normalize(s),s),text(nfkd.normalize(s),s)};
            if(Arrays.stream(row).skip(1).anyMatch(x->x!=0)) full.add(row);
            String decomposition=nfc.getRawDecomposition(cp);
            if(decomposition!=null&&decomposition.codePointCount(0,decomposition.length())==2) {
                int a=decomposition.codePointAt(0),b=decomposition.codePointAt(Character.charCount(a));
                if(nfc.composePair(a,b)==cp) pairs.add(new int[]{a,b,cp});
            }
        }
        ranges.add(new int[]{start,0x10ffff,previous});
        pairs.sort(Comparator.<int[]>comparingInt(a->a[0]).thenComparingInt(a->a[1]));
        try(DataOutputStream out=new DataOutputStream(new BufferedOutputStream(Files.newOutputStream(Path.of(args[0]))))) {
            out.writeInt(0x50535531);out.writeInt(ranges.size());out.writeInt(simple.size());out.writeInt(full.size());out.writeInt(pairs.size());
            for(List<int[]> rows:List.of(ranges,simple,full,pairs)) for(int[] row:rows) for(int n:row) out.writeInt(n);
            strings.writeTo(out);
        }
        System.out.println("Unicode 15.1: ranges="+ranges.size()+", simple="+simple.size()+", full="+full.size()+", compositions="+pairs.size()+", strings="+strings.size());
        for(int n=0;n<UCharacter.WordBreak.COUNT;n++) System.out.println(n+"="+UCharacter.getPropertyValueName(UProperty.WORD_BREAK,n,UProperty.NameChoice.LONG));
    }
}
