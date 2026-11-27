import java.util.*;
@SuppressWarnings({"unchecked","rawtypes"})
public class InvocationConsumerOracle {
    public static void main(String[] args) {
        InvocationConsumerProbe p = new InvocationConsumerProbe();
        String text = new String("alpha"); p.left=text; p.right="beta";
        System.out.println("format="+p.format()+":"+p.marks);
        p.marks=0;p.left=null;p.right=null;System.out.println("format-null="+p.format()+":"+p.marks);
        p.marks=0;p.left=text;p.right="beta";System.out.println("repeated="+p.repeated()+":"+p.marks);
        p.marks=0;System.out.println("twins="+p.twins()+":"+p.marks);
        RuntimeException failure=new IllegalStateException("retained");p.failure=failure;p.marks=0;
        try{p.format();throw new AssertionError();}catch(RuntimeException caught){System.out.println("throw="+(caught==failure)+":"+p.marks);}p.failure=null;
        Integer wrong=Integer.valueOf(7);System.out.println("erased-integer="+p.erasedTail(wrong));
        try{p.assigned(wrong);throw new AssertionError();}catch(ClassCastException caught){System.out.println("assigned-integer="+caught.getClass().getName());}
        try{p.explicit(wrong);throw new AssertionError();}catch(ClassCastException caught){System.out.println("explicit-integer="+caught.getClass().getName());}
        System.out.println("erased-null="+p.erasedTail(null));System.out.println("assigned-null="+(p.assigned(null)==null));
        List raw=new ArrayList();raw.add(wrong);raw.add(text);raw.add(null);List<?> list=p.rawList(raw);
        System.out.println("views-list="+(list==raw)+":"+(list.get(0)==wrong)+":"+(list.get(1)==text)+":"+(list.get(2)==null)+":"+list.size());
        raw.add(text);System.out.println("view-mutation="+list.size()+":"+(list.get(3)==text));
        ArrayList array=new ArrayList();array.add(wrong);array.add(text);array.add(null);Collection<?> collection=p.rawArrayList(array);Object[] elements=collection.toArray();
        System.out.println("views-array="+(collection==array)+":"+(elements[0]==wrong)+":"+(elements[1]==text)+":"+(elements[2]==null)+":"+collection.size());
        array.add(text);System.out.println("view-array-mutation="+collection.size()+":"+(collection.toArray()[3]==text));
        System.out.println("views-null="+(p.rawList(null)==null)+":"+(p.rawArrayList(null)==null));
        String equal=new String("alpha");
        System.out.println("negated-distinct="+p.negated(text,equal)+":"+(text!=equal));
        System.out.println("negated-unequal="+p.negated(text,"beta"));
        System.out.println("negated-null-argument="+p.negated(text,null));
        try{p.negated(null,text);throw new AssertionError();}catch(NullPointerException caught){System.out.println("negated-null-receiver="+caught.getClass().getName());}
        p.left=text;p.right="beta";p.marks=0;System.out.println("negated-ordered="+p.negatedOrdered()+":"+p.marks);
        p.left=null;p.right=text;p.marks=0;try{p.negatedOrdered();throw new AssertionError();}catch(NullPointerException caught){System.out.println("negated-ordered-null="+caught.getClass().getName()+":"+p.marks);}
        p.marks=0;System.out.println("negated-lazy-skip="+p.negatedLazy(true)+":"+p.marks);
        p.left=text;p.right=equal;p.marks=0;System.out.println("negated-lazy-reached="+p.negatedLazy(false)+":"+p.marks);
    }
}
