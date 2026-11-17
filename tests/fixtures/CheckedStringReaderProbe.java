import java.io.*;

public class CheckedStringReaderProbe {
    static int effects;
    static String absent(){effects=effects*10+1;return null;}
    static String later(){effects=effects*10+2;return "later";}
    static StringReader wrap(String text){return new StringReader(text);}
    static int consume(Reader value,String ignored){return 19;}
    public static int run() throws IOException {
        effects=0;
        try {wrap(absent());return 1;}catch(NullPointerException expected){}
        if(effects!=1)return 2;
        effects=0;
        try {consume(new StringReader(absent()),later());return 3;}catch(NullPointerException expected){}
        if(effects!=1)return 4;
        try {new StringReader(null);return 5;}catch(NullPointerException expected){}
        StringReader reader=wrap("\uD800\r\nZ");
        StringReader alias=reader;
        reader.mark(20);
        if(reader.read()!=0xD800||alias.read()!=13)return 6;
        alias.reset();
        if(reader.read()!=0xD800)return 7;
        reader.close();
        try {alias.read();return 8;}catch(IOException expected){}
        StringReader empty=new StringReader("");
        if(empty.read()!=-1)return 9;
        BufferedReader lines=new BufferedReader(new StringReader("a\r\nb\rc\n"));
        if(!"a".equals(lines.readLine())||!"b".equals(lines.readLine())||!"c".equals(lines.readLine())||lines.readLine()!=null)return 10;
        return 0;
    }
    public static void main(String[] args) throws IOException {
        int observed=run();
        if(observed!=0)throw new AssertionError(observed);
        System.out.println(0);
    }
}
