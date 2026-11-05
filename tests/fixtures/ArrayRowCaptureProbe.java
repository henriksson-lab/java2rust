public class ArrayRowCaptureProbe {
    static int roots, rows, columns, rightSides;
    static java.lang.String trace="";
    static int[][] root(int[][] matrix){roots++;trace+="R";return matrix;}
    static int row(){rows++;trace+="O";return 0;}
    static int column(){columns++;trace+="C";return 0;}
    static int replaceColumn(int[][] matrix){columns++;trace+="C";matrix[0]=new int[]{100};return 0;}
    static int value(){rightSides++;trace+="V";return 5;}
    static int replaceRight(int[][] matrix){rightSides++;trace+="V";matrix[0]=new int[]{100};return 5;}
    static int replacePlainRight(int[][] matrix){rightSides++;trace+="V";matrix[0]=new int[]{200};return 7;}
    static void reset(){roots=0;rows=0;columns=0;rightSides=0;trace="";}
    static boolean once(){return roots==1 && rows==1 && columns==1 && rightSides==1 && trace.equals("ROCV");}
    static void report(java.lang.String name,boolean pass){System.out.println(name+":"+pass);if(!pass)throw new AssertionError(name);}
    public static void main(java.lang.String[] args){
        reset();
        int[][] matrix=new int[][]{{4}};
        int result=(root(matrix)[row()][column()]+=replaceRight(matrix));
        report("rhs-replacement-keeps-selected-row",result==9 && matrix[0][0]==100 && once());
        reset();
        matrix=new int[][]{{4}};
        result=(root(matrix)[row()][replaceColumn(matrix)]+=value());
        report("column-replacement-before-old-read",result==9 && matrix[0][0]==100 && once());
        reset();
        matrix=new int[][]{{4}};
        result=(root(matrix)[row()][replaceColumn(matrix)]=replacePlainRight(matrix));
        report("plain-store-keeps-selected-row",result==7 && matrix[0][0]==200 && once());
        reset();
        matrix=new int[1][];
        boolean caught=false;
        try {root(matrix)[row()][column()]+=value();} catch(NullPointerException expected){caught=true;}
        boolean compound=caught && roots==1 && rows==1 && columns==1 && rightSides==0 && trace.equals("ROC") && matrix[0]==null;
        reset();
        caught=false;
        try {root(matrix)[row()][column()]=value();} catch(NullPointerException expected){caught=true;}
        report("null-row-compound-plain-rhs-order",compound && caught && once() && matrix[0]==null);
    }
}
