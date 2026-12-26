// Offline mathematical study. No Sudoku runtime or external services.
#[path = "../../crates/gl-core/src/latin_trade_study.rs"]
mod latin_trade_study;
use latin_trade_study::{LatinSquare,ComponentOutcome,trade_component,encode_trade_component,decode_trade_component};
use std::io::Read;

fn square(order:&str,grid:&str)->Option<LatinSquare>{
    let n=order.parse::<usize>().ok()?;
    if !(1..=8).contains(&n)||order!=n.to_string()||grid.len()!=n*n||
        !grid.bytes().all(|b|b.is_ascii_digit()){return None;}
    LatinSquare::new(n,grid.bytes().map(|b|b-b'0').collect())
}

fn main(){
    let args:Vec<String>=std::env::args().skip(1).collect();
    let result=(||->Option<String>{
        match args.as_slice(){
            [cmd,n,grid] if cmd=="inspect"=>{
                let s=square(n,grid)?;
                let neighbors=s.distinct_neighbors();
                Some(format!("order={}\nraw_moves={}\ndistinct_neighbors={}\n",s.order(),
                    neighbors.values().map(Vec::len).sum::<usize>(),neighbors.len()))
            }
            [cmd,n,grid,budget] if cmd=="component"=>{
                let s=square(n,grid)?;
                match trade_component(&s,budget.parse().ok()?){
                    ComponentOutcome::Complete(p)=>encode_trade_component(&p),
                    ComponentOutcome::Unknown{discovered}=>{
                        eprintln!("unknown: discovered={discovered}");
                        std::process::exit(3)
                    }
                    ComponentOutcome::Invalid=>None,
                }
            }
            [cmd,n,grid,path] if cmd=="verify"=>{
                let s=square(n,grid)?;
                let metadata=std::fs::metadata(path).ok()?;
                if !metadata.is_file()||metadata.len()>100_000{return None;}
                let mut text=String::new();
                std::fs::File::open(path).ok()?.take(100_001).read_to_string(&mut text).ok()?;
                if text.len()>100_000{return None;}
                let p=decode_trade_component(&s,&text)?;
                Some(format!("verified vertices={} edges={}\n",p.members.len(),p.undirected_edges))
            }
            _=>None,
        }
    })();
    match result{
        Some(output)=>print!("{}",output),
        None=>{
            eprintln!("usage: latin-study inspect N GRID | component N GRID BUDGET | verify N GRID FILE");
            std::process::exit(2)
        }
    }
}
