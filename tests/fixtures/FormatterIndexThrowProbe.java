public class FormatterIndexThrowProbe {
    static String trace="";
    static final class Marker {
        String name;
        boolean fail;
        Marker(String name,boolean fail){this.name=name;this.fail=fail;}
        public String toString(){trace+=name;if(fail)throw new IllegalStateException("display");return name;}
    }
    public static int run(){
        Object[] values={new Marker("a",true),new Marker("b",false)};
        try {String.format("%s/%<s/%s",values);return 1;}
        catch(IllegalStateException expected){if(!expected.getMessage().equals("display"))return 2;}
        if(!trace.equals("a"))return 3;
        return 0;
    }
    public static void main(String[] args){System.out.println(run());}
}
