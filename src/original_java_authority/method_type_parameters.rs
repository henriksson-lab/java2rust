//! Original named-method binders and actual javac erasures. These facts grant
//! neither a current logical-name projection nor a reference conversion.
use super::*;
use crate::diagnostics::Span;
use executable_selection::{path,span};
use std::collections::BTreeSet;

#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct VerifiedMethodTypeParameter {
    source:PathBuf,
    declaration:OriginalDeclarationId,
    index:usize,
    name:String,
    selected:OriginalJavaTypeSelection,
    erased:OriginalJavaTypeSelection,
    descriptor:String,
}
impl VerifiedMethodTypeParameter {
    pub(crate) fn source(&self)->&Path{&self.source}
    pub(crate) fn declaration(&self)->&OriginalDeclarationId{&self.declaration}
    pub(crate) fn index(&self)->usize{self.index}
    pub(crate) fn name(&self)->&str{&self.name}
    pub(crate) fn selected(&self)->&OriginalJavaTypeSelection{&self.selected}
    pub(crate) fn erased(&self)->&OriginalJavaTypeSelection{&self.erased}
    pub(crate) fn descriptor(&self)->&str{&self.descriptor}
}
pub(super) fn descriptor(graph:&OriginalJavaTypeSelection,bindings:&[VerifiedMethodTypeParameter])->Option<String>{
    if let OriginalJavaTypeSelection::TypeVariable{..}=graph {
        let mut matches=bindings.iter().filter(|b|&b.selected==graph);
        let row=matches.next()?;if matches.next().is_some(){return None}Some(row.descriptor.clone())
    }else if let OriginalJavaTypeSelection::Array(child)=graph {
        Some(format!("[{}",descriptor(child,bindings)?))
    }else{executable_types::graph_descriptor(graph)}
}
pub(crate) fn erase(graph:&OriginalJavaTypeSelection,bindings:&[VerifiedMethodTypeParameter])->Result<OriginalJavaTypeSelection,String>{
    use OriginalJavaTypeSelection as T;
    Ok(match graph {
        T::TypeVariable{..}=>{
            let rows=bindings.iter().filter(|b|&b.selected==graph).collect::<Vec<_>>();
            let [row]=rows.as_slice()else{return Err("functional type variable lacks its exact original method binder".into())};row.erased.clone()
        },
        T::Declared{binary_name,module,origin,enclosing,arguments}=>T::Declared{binary_name:binary_name.clone(),module:module.clone(),origin:origin.clone(),
            enclosing:enclosing.as_deref().map(|g|erase(g,bindings).map(Box::new)).transpose()?,arguments:arguments.iter().map(|g|erase(g,bindings)).collect::<Result<_,_>>()?},
        T::Array(child)=>T::Array(Box::new(erase(child,bindings)?)),
        T::Wildcard{upper,lower}=>T::Wildcard{upper:upper.as_deref().map(|g|erase(g,bindings).map(Box::new)).transpose()?,lower:lower.as_deref().map(|g|erase(g,bindings).map(Box::new)).transpose()?},
        _=>graph.clone(),
    })
}
fn find(node:tree_sitter::Node<'_>,position:Span)->Option<tree_sitter::Node<'_>>{
    if node.start_byte()==position.start()&&node.end_byte()==position.end(){return Some(node)}
    let mut cursor=node.walk();node.named_children(&mut cursor).find_map(|n|find(n,position))
}
fn parameters(method:tree_sitter::Node<'_>)->Vec<tree_sitter::Node<'_>>{
    let mut parent_cursor=method.walk();
    let Some(list)=method.named_children(&mut parent_cursor).find(|n|n.kind()=="type_parameters")else{return vec![]};
    let mut cursor=list.walk();list.named_children(&mut cursor).filter(|n|n.kind()=="type_parameter").collect()
}
pub(super) fn parse_epoch(tail:&str,sources:&BTreeMap<PathBuf,String>,parsed:&mut BTreeMap<PathBuf,crate::parser::ParsedProgram>)
    ->Result<(String,Vec<VerifiedMethodTypeParameter>),String>{
    let mut rest=String::new();let mut rows=vec![];let mut keys=BTreeSet::new();let mut terminal=false;
    for line in tail.split_inclusive('\n') {
        let mut fields=line.trim_end_matches('\n').split('\t');let tag=fields.next().unwrap_or("");
        if !tag.starts_with("METHOD_TYPE_PARAMETER_"){rest.push_str(line);continue}
        if terminal{return Err("method type parameter rows after epoch".into())}
        let f=fields.map(decode64).collect::<Result<Vec<_>,_>>()?;
        if tag=="METHOD_TYPE_PARAMETER_EPOCH_V1" {
            if f.len()!=2||f[0].parse::<usize>().ok()!=Some(rows.len())||f[1]!="PUBLIC_JAVAC_METHOD_TYPE_PARAMETER_EPOCH_V1"{return Err("incomplete method type parameter epoch".into())}
            terminal=true;continue
        }
        if tag!="METHOD_TYPE_PARAMETER_V1"||f.len()!=18||f[17]!="PUBLIC_JAVAC_METHOD_TYPE_PARAMETER_ERASURE_V1"{return Err("invalid method type parameter proof".into())}
        let source=path(&f[0],sources)?;let text=&sources[&source];let method_span=span(text,&f,1)?;let owner_span=span(text,&f,5)?;let parameter_span=span(text,&f,10)?;
        let unit=parsed.entry(source.clone()).or_insert_with(||crate::parser::parse_java_source(text));
        let owner=executable_types::original_owner(unit,owner_span,&f[8])?.ok_or("type parameter original owner absent")?;
        let declaration=unit.original_syntax.named_declaration_at(method_span,"method_declaration")
            .filter(|id|id.is_direct_method_of(&owner)&&id.original_name()==f[4]).ok_or("type parameter original method absent")?.clone();
        let mut parser=tree_sitter::Parser::new();parser.set_language(&tree_sitter_java::LANGUAGE.into()).map_err(|e|e.to_string())?;
        let tree=parser.parse(text,None).ok_or("type parameter syntax absent")?;
        let method=find(tree.root_node(),method_span).ok_or("type parameter method syntax absent")?;
        let index=f[9].parse::<usize>().map_err(|_|"type parameter index invalid")?;
        let params=parameters(method);let node=params.get(index).ok_or("type parameter index absent")?;
        let mut cursor=node.walk();let name=node.named_children(&mut cursor).find(|n|matches!(n.kind(),"identifier"|"type_identifier")).ok_or("type parameter name absent")?;
        if Span::new(node.start_byte(),node.end_byte())!=parameter_span || crate::parser::expression_identifier_name(&text[name.byte_range()])!=f[13] {
            return Err("type parameter declaration/name differs".into())
        }
        let selected=decode_original_type_selection(&f[14]).ok_or("type parameter graph absent")?;
        if !matches!(&selected,OriginalJavaTypeSelection::TypeVariable{identity}if identity.starts_with(&format!("{}#{}(",f[8],f[4]))&&identity.ends_with(&format!(":{}",f[13]))) {
            return Err("type variable has another original owner/method/name".into())
        }
        let erased=decode_original_type_selection(&f[15]).ok_or("type parameter erasure graph absent")?;
        if !matches!(erased,OriginalJavaTypeSelection::Declared{ref arguments,..}if arguments.is_empty())
            || executable_types::graph_descriptor(&erased).as_deref()!=Some(f[16].as_str()){return Err("type parameter erasure must have an actual declared carrier/ABI".into())}
        if !keys.insert((source.clone(),method_span.start(),method_span.end(),index)){return Err("duplicate method type parameter".into())}
        rows.push(VerifiedMethodTypeParameter{source,declaration,index,name:f[13].clone(),selected,erased,descriptor:f[16].clone()});
    }
    let mut expected=BTreeSet::new();
    for (source,text) in sources {
        let mut parser=tree_sitter::Parser::new();parser.set_language(&tree_sitter_java::LANGUAGE.into()).map_err(|e|e.to_string())?;
        let tree=parser.parse(text,None).ok_or("type parameter census syntax absent")?;
        fn walk(node:tree_sitter::Node<'_>,source:&Path,expected:&mut BTreeSet<(PathBuf,usize,usize,usize)>){
            if node.kind()=="method_declaration" {for (i,_) in parameters(node).iter().enumerate(){expected.insert((source.to_owned(),node.start_byte(),node.end_byte(),i));}}
            let mut cursor=node.walk();for child in node.named_children(&mut cursor){walk(child,source,expected)}
        }
        walk(tree.root_node(),source,&mut expected);
    }
    if keys!=expected || (!keys.is_empty()&&!terminal){return Err("method type parameter census/epoch differs".into())}
    Ok((rest,rows))
}
