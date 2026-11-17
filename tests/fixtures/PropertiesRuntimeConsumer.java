import java.util.Properties;
        public class PropertiesRuntimeConsumer {
            public static int run(){Properties value=PropertiesRuntimeFactory.create();value.setProperty("key","value");return "value".equals(value.getProperty("key"))?0:1;}
            public static void main(String[] args){int observed=run();if(observed!=0)throw new AssertionError(observed);System.out.println(0);}
        }