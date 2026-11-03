class LegacyCharCountCaller {
    public static void main(String[] args) {
        JavaStringUppercaseCharArrayReplace value=new JavaStringUppercaseCharArrayReplace();
        if(!value.normalize("xX").equals("2323"))throw new AssertionError(1);
        String text=new String(new char[]{(char)0xd800,(char)0xd83d,(char)0xde00,(char)0xdc00});
        if(value.count(text)!=4)throw new AssertionError(2);
        if(value.count("")!=0)throw new AssertionError(3);
        System.out.println(0);
    }
}
class LegacyCharConstructorCaller {
    public static void main(String[] args) {
        CharArrayStringConstructor value=new CharArrayStringConstructor();
        String text=new String(new char[]{(char)0xd800,(char)0xd83d,(char)0xde00,(char)0xdc00});
        String fresh=value.fromLocal(text);
        if(!fresh.equals(text)||fresh==text)throw new AssertionError(1);
        if(value.getLetters()!=null)throw new AssertionError(2);
        try{value.fromField();throw new AssertionError(3);}catch(NullPointerException expected){}
        try{value.fromGetter();throw new AssertionError(4);}catch(NullPointerException expected){}
        System.out.println(0);
    }
}
