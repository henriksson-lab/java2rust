import java.util.regex.Pattern;
public final class CheckedSequenceSplitProbe {
 static String trace="";
 static final class Sequence implements CharSequence {
  final String text;final int mode;final String id;
  Sequence(String text,int mode,String id){this.text=text;this.mode=mode;this.id=id;}
  public int length(){trace=trace+id+".L;";return text.length();}
  public char charAt(int index){trace=trace+id+".C"+index+";";if(mode==5)throw new IllegalStateException("read");return text.charAt(index);}
  public CharSequence subSequence(int start,int end){trace=trace+id+".S"+start+":"+end+";";if(mode==2)return null;if(mode==3)throw new IllegalArgumentException("slice");return new Sequence(text.substring(start,end),mode,"slice"+start+":"+end);}
  public String toString(){trace=trace+id+".T;";if(mode==1)return null;if(mode==4)throw new UnsupportedOperationException("text");return id.equals("root")?"WHOLE":"PART("+id+")";}
 }
 public static int run(){
  Pattern p=Pattern.compile("\\|");
  trace="";String[] a=p.split(new Sequence("abc",0,"root"),1);
  if(a.length!=1||!a[0].equals("WHOLE"))return 1;
  if(!trace.equals("root.L;root.C0;root.C1;root.C2;root.T;"))return 2;
  trace="";a=p.split(new Sequence("a|b|",0,"root"),1);
  if(a.length!=1||!a[0].equals("PART(slice0:4)"))return 3;
  if(!trace.equals("root.L;root.C0;root.C1;root.L;root.S0:4;slice0:4.T;root.C2;root.C3;"))return 4;
  trace="";a=Pattern.compile("").split(new Sequence("abc",0,"root"),1);
  if(a.length!=1||!a[0].equals("WHOLE"))return 5;
  if(!trace.equals("root.L;root.L;root.S0:3;slice0:3.T;root.T;"))return 6;
  trace="";a=p.split(new Sequence("abc",1,"root"),0);if(a.length!=1||a[0]!=null)return 7;
  trace="";try{p.split(new Sequence("a|b",2,"root"),0);return 8;}catch(NullPointerException expected){}
  trace="";try{p.split(new Sequence("a|b",3,"root"),2);return 9;}catch(IllegalArgumentException expected){}
  trace="";try{p.split(new Sequence("abc",4,"root"),0);return 10;}catch(UnsupportedOperationException expected){}
  trace="";try{p.split(new Sequence("a|b",5,"root"),1);return 11;}catch(IllegalStateException expected){}
  trace="";a=p.split(new Sequence("a|b|",0,"root"),2);
  if(a.length!=2||!a[0].equals("PART(slice0:1)")||!a[1].equals("PART(slice2:4)"))return 12;
  if(!trace.equals("root.L;root.C0;root.C1;root.S0:1;slice0:1.T;root.C2;root.C3;root.L;root.S2:4;slice2:4.T;"))return 13;
  return 0;
 }
 public static void main(String[] args){System.out.println(run());}
}
