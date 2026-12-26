//! Standalone finite Latin-square trade mathematics over abstract symbols.
//! This deliberately has no Sudoku box constraints or solver dependencies.

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LatinSquare {
    n: usize,
    cells: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RowTrade {
    pub first: usize,
    pub second: usize,
    /// Sorted, distinct column indices of one minimal balanced cycle.
    pub columns: Vec<usize>,
}

impl LatinSquare {
    /// A complete square of order 1..8, represented by symbols 0..n-1.
    pub fn new(n: usize, cells: Vec<u8>) -> Option<Self> {
        if !(1..=8).contains(&n) || cells.len()!=n*n ||
            cells.iter().any(|&v| v as usize >= n) { return None; }
        let expected = (1u16<<n)-1;
        for r in 0..n {
            let mut row=0u16;
            let mut col=0u16;
            for c in 0..n {
                row |= 1u16<<cells[r*n+c];
                col |= 1u16<<cells[c*n+r];
            }
            if row!=expected || col!=expected { return None; }
        }
        Some(Self { n,cells })
    }

    pub fn order(&self) -> usize { self.n }
    pub fn cells(&self) -> &[u8] { &self.cells }

    /// Each minimal nonempty balanced subset between two rows is a cycle
    /// of the permutation mapping bottom symbols to top-row positions.
    pub fn row_trades(&self, first: usize, second: usize) -> Option<Vec<RowTrade>> {
        if first>=second || second>=self.n { return None; }
        let n=self.n;
        let mut top_pos=vec![0;n];
        for c in 0..n { top_pos[self.cells[first*n+c] as usize]=c; }
        let mut seen=vec![false;n];
        let mut trades=Vec::new();
        for start in 0..n {
            if seen[start] { continue; }
            let mut columns=Vec::new();
            let mut current=start;
            while !seen[current] {
                seen[current]=true;
                columns.push(current);
                current=top_pos[self.cells[second*n+current] as usize];
            }
            columns.sort_unstable();
            trades.push(RowTrade { first,second,columns });
        }
        trades.sort();
        Some(trades)
    }

    pub fn all_row_trades(&self) -> Vec<RowTrade> {
        let mut out=Vec::new();
        for a in 0..self.n {
            for b in a+1..self.n { out.extend(self.row_trades(a,b).unwrap()); }
        }
        out
    }

    /// Only a single canonical minimal cycle is accepted. A union of
    /// disjoint cycles is a balanced subset, but not a minimal trade.
    pub fn apply_row_trade(&self, trade: &RowTrade) -> Option<Self> {
        if !self.row_trades(trade.first,trade.second)?.contains(trade) { return None; }
        let mut cells=self.cells.clone();
        for &c in &trade.columns { cells.swap(trade.first*self.n+c,trade.second*self.n+c); }
        Self::new(self.n,cells)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn enumerate(n: usize) -> Vec<LatinSquare> {
        fn fill(n:usize, cells:&mut Vec<u8>, out:&mut Vec<LatinSquare>) {
            if cells.len()==n*n {
                out.push(LatinSquare::new(n,cells.clone()).unwrap());
                return;
            }
            let row=cells.len()/n;
            let col=cells.len()%n;
            for symbol in 0..n as u8 {
                if cells[row*n..].contains(&symbol) ||
                   (0..row).any(|r| cells[r*n+col]==symbol) { continue; }
                cells.push(symbol);
                fill(n,cells,out);
                cells.pop();
            }
        }
        let mut out=Vec::new();
        fill(n,&mut Vec::new(),&mut out);
        out
    }

    fn balanced(s:&LatinSquare,a:usize,b:usize,mask:usize) -> bool {
        let mut x=0u16;
        let mut y=0u16;
        for c in 0..s.n {
            if mask&(1<<c)!=0 {
                x|=1<<s.cells[a*s.n+c];
                y|=1<<s.cells[b*s.n+c];
            }
        }
        x==y
    }

    #[test]
    fn latin_minimal_trades_match_all_order_four_balanced_subsets() {
        let squares=enumerate(4);
        assert_eq!(squares.len(),576);
        let mut two=0;
        let mut four=0;
        for square in squares {
            for a in 0..4 {
                for b in a+1..4 {
                    let mut expected=Vec::new();
                    for mask in 1..16 {
                        if balanced(&square,a,b,mask) &&
                            !(1..mask).any(|sub| sub&mask==sub && balanced(&square,a,b,sub)) {
                            expected.push(RowTrade { first:a,second:b,
                                columns:(0..4).filter(|c| mask&(1<<c)!=0).collect() });
                        }
                    }
                    expected.sort();
                    let actual=square.row_trades(a,b).unwrap();
                    assert_eq!(actual,expected);
                    assert_eq!(actual.iter().map(|t|t.columns.len()).sum::<usize>(),4);
                    for trade in actual {
                        if trade.columns.len()==2 { two+=1; } else { four+=1; }
                        let moved=square.apply_row_trade(&trade).unwrap();
                        assert_ne!(moved,square);
                        assert_eq!(moved.apply_row_trade(&trade),Some(square.clone()));
                    }
                }
            }
        }
        assert_eq!((two,four),(3456,1728));
    }

    #[test]
    fn latin_trade_rejects_nonminimal_and_invalid_inputs() {
        let square=LatinSquare::new(4,(0..16).map(|i| ((i/4+i%4)%4) as u8).collect()).unwrap();
        assert!(square.apply_row_trade(&RowTrade{first:0,second:2,columns:vec![0,1,2,3]}).is_none());
        assert!(square.apply_row_trade(&RowTrade{first:0,second:2,columns:vec![2,0]}).is_none());
        assert!(square.apply_row_trade(&RowTrade{first:0,second:2,columns:vec![0]}).is_none());
        assert!(square.row_trades(2,2).is_none());
        assert!(LatinSquare::new(4,vec![0;16]).is_none());
        assert!(LatinSquare::new(9,vec![0;81]).is_none());
        let one=LatinSquare::new(1,vec![0]).unwrap();
        assert!(one.all_row_trades().is_empty());
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TradeAxis { Row, Column }

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AxisTrade {
    pub axis: TradeAxis,
    pub trade: RowTrade,
}

impl LatinSquare {
    pub fn transpose(&self) -> Self {
        let n=self.n;
        Self { n, cells:(0..n*n).map(|i|self.cells[(i%n)*n+i/n]).collect() }
    }

    pub fn all_axis_trades(&self) -> Vec<AxisTrade> {
        let row=self.all_row_trades().into_iter().map(|trade|AxisTrade{axis:TradeAxis::Row,trade});
        let column=self.transpose().all_row_trades().into_iter()
            .map(|trade|AxisTrade{axis:TradeAxis::Column,trade});
        row.chain(column).collect()
    }

    pub fn apply_axis_trade(&self, trade:&AxisTrade) -> Option<Self> {
        match trade.axis {
            TradeAxis::Row => self.apply_row_trade(&trade.trade),
            TradeAxis::Column => self.transpose().apply_row_trade(&trade.trade).map(|s|s.transpose())
        }
    }

    /// Distinct neighboring squares, retaining all canonical move witnesses.
    /// A two-by-two intercalate is represented along both axes but is one
    /// undirected mathematical edge, not two independent neighbors.
    pub fn distinct_neighbors(&self) -> std::collections::BTreeMap<LatinSquare,Vec<AxisTrade>> {
        let mut out=std::collections::BTreeMap::new();
        for trade in self.all_axis_trades() {
            let next=self.apply_axis_trade(&trade).expect("enumerated trade is valid");
            out.entry(next).or_insert_with(Vec::new).push(trade);
        }
        out
    }
}

#[cfg(test)]
mod axis_tests {
    use super::*;

    // Direct independent subset enumeration on either axis, without transpose
    // or the producer's permutation-cycle construction.
    fn direct_neighbors(s:&LatinSquare) -> std::collections::BTreeSet<LatinSquare> {
        let n=s.n;
        let mut out=std::collections::BTreeSet::new();
        for axis in 0..2 {
            let idx=|r:usize,c:usize| if axis==0 {r*n+c} else {c*n+r};
            for a in 0..n {
                for b in a+1..n {
                    let is_balanced=|mask:usize| {
                        let mut x=0u16;
                        let mut y=0u16;
                        for i in 0..n {
                            if mask&(1<<i)!=0 {
                                x|=1<<s.cells[idx(a,i)];
                                y|=1<<s.cells[idx(b,i)];
                            }
                        }
                        x==y
                    };
                    for mask in 1..(1usize<<n) {
                        if !is_balanced(mask) ||
                            (1..mask).any(|sub|sub&mask==sub&&is_balanced(sub)) {continue;}
                        let mut cells=s.cells.clone();
                        for i in 0..n {
                            if mask&(1<<i)!=0 { cells.swap(idx(a,i),idx(b,i)); }
                        }
                        out.insert(LatinSquare::new(n,cells).unwrap());
                    }
                }
            }
        }
        out
    }

    #[test]
    fn latin_axis_trade_neighborhood_matches_all_order_four_direct_oracles() {
        let mut raw=0;
        let mut unique=0;
        for square in super::tests::enumerate(4) {
            let neighbors=square.distinct_neighbors();
            assert_eq!(neighbors.keys().cloned().collect::<std::collections::BTreeSet<_>>(),
                       direct_neighbors(&square));
            assert_eq!(neighbors.len(),12);
            for (next,witnesses) in &neighbors {
                assert!(!witnesses.is_empty());
                for w in witnesses {
                    assert_eq!(next.apply_axis_trade(w),Some(square.clone()));
                }
                if witnesses.len()==2 {
                    assert!(witnesses.iter().all(|w|w.trade.columns.len()==2));
                    assert_ne!(witnesses[0].axis,witnesses[1].axis);
                } else { assert_eq!(witnesses.len(),1); }
            }
            raw+=neighbors.values().map(Vec::len).sum::<usize>();
            unique+=neighbors.len();
        }
        assert_eq!((raw,unique),(10368,6912));
    }

    #[test]
    fn latin_column_trade_and_order_eight_replay() {
        let s=LatinSquare::new(8,(0..64).map(|i| ((i/8+i%8)%8)as u8).collect()).unwrap();
        assert_eq!(s.transpose().transpose(),s);
        let column=AxisTrade{axis:TradeAxis::Column,
            trade:RowTrade{first:0,second:4,columns:vec![0,4]}};
        let next=s.apply_axis_trade(&column).unwrap();
        assert_eq!(next.apply_axis_trade(&column),Some(s.clone()));
        assert_eq!(s.distinct_neighbors().keys().cloned().collect::<std::collections::BTreeSet<_>>(),
                   direct_neighbors(&s));
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TradeParent {
    pub prior: usize,
    pub movement: AxisTrade,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TradeComponent {
    /// Discovery order, root first. Each later vertex has an earlier parent.
    pub members: Vec<LatinSquare>,
    pub parents: Vec<Option<TradeParent>>,
    pub undirected_edges: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComponentOutcome {
    Complete(TradeComponent),
    Unknown { discovered: usize },
    Invalid,
}

/// Bounded exact breadth-first traversal of the abstract trade graph.
/// Only orders 1..4 are supported. Budget exhaustion never returns a
/// partial component as though it were closed.
pub fn trade_component(root:&LatinSquare, vertex_budget:usize) -> ComponentOutcome {
    use std::collections::BTreeMap;
    if root.n>4 || vertex_budget>576 {return ComponentOutcome::Invalid;}
    if vertex_budget==0 {return ComponentOutcome::Unknown{discovered:0};}
    let mut members=vec![root.clone()];
    let mut parents=vec![None];
    let mut index=BTreeMap::from([(root.clone(),0)]);
    let mut cursor=0;
    let mut directed_edges=0;
    while cursor<members.len() {
        let neighbors=members[cursor].distinct_neighbors();
        directed_edges+=neighbors.len();
        for (next,witnesses) in neighbors {
            if index.contains_key(&next) { continue; }
            if members.len()==vertex_budget {
                return ComponentOutcome::Unknown{discovered:members.len()};
            }
            index.insert(next.clone(),members.len());
            members.push(next);
            parents.push(Some(TradeParent{prior:cursor,movement:witnesses[0].clone()}));
        }
        cursor+=1;
    }
    ComponentOutcome::Complete(TradeComponent{members,parents,undirected_edges:directed_edges/2})
}

/// Independent subset checker: verifies the actual swapped rows or columns
/// and tests every proper nonempty subset for minimality. No cycle discovery.
pub fn replay_axis_trade(s:&LatinSquare,t:&AxisTrade) -> Option<LatinSquare> {
    if s.n>8 || t.trade.first>=t.trade.second || t.trade.second>=s.n ||
        t.trade.columns.is_empty() ||
        t.trade.columns.iter().any(|&c|c>=s.n) ||
        t.trade.columns.windows(2).any(|w|w[0]>=w[1]) { return None; }
    let a=t.trade.first;
    let b=t.trade.second;
    let idx=|r:usize,c:usize| if t.axis==TradeAxis::Row {r*s.n+c} else {c*s.n+r};
    let good=|mask:usize| {
        let mut first=0u16;
        let mut second=0u16;
        for (j,&c) in t.trade.columns.iter().enumerate() {
            if mask&(1<<j)!=0 {
                first|=1<<s.cells[idx(a,c)];
                second|=1<<s.cells[idx(b,c)];
            }
        }
        first==second
    };
    let full=(1usize<<t.trade.columns.len())-1;
    if !good(full) || (1..full).any(good) {return None;}
    let mut cells=s.cells.clone();
    for &c in &t.trade.columns {cells.swap(idx(a,c),idx(b,c));}
    LatinSquare::new(s.n,cells)
}

/// Verify membership by a spanning witness tree and closure by independent
/// enumeration of every possible balanced subset. This establishes the
/// exact connected component for the supplied finite root and move rules.
pub fn verify_trade_component(root:&LatinSquare,proof:&TradeComponent) -> bool {
    use std::collections::BTreeSet;
    let n=root.n;
    if n>4 || proof.members.is_empty() || proof.members.len()>576 ||
        proof.members.len()!=proof.parents.len() || &proof.members[0]!=root ||
        proof.parents[0].is_some() ||
        proof.members.iter().any(|s|s.n!=n) {return false;}
    let known:BTreeSet<_>=proof.members.iter().cloned().collect();
    if known.len()!=proof.members.len() {return false;}
    for i in 1..proof.members.len() {
        let Some(parent)=&proof.parents[i] else {return false;};
        if parent.prior>=i ||
            replay_axis_trade(&proof.members[parent.prior],&parent.movement).as_ref()!=Some(&proof.members[i]) {
            return false;
        }
    }
    let mut directed_edges=0;
    for square in &proof.members {
        let mut neighbors=BTreeSet::new();
        for axis in [TradeAxis::Row,TradeAxis::Column] {
            for a in 0..n { for b in a+1..n {
                for mask in 1..(1usize<<n) {
                    let columns=(0..n).filter(|c|mask&(1<<c)!=0).collect();
                    let t=AxisTrade{axis,trade:RowTrade{first:a,second:b,columns}};
                    if let Some(next)=replay_axis_trade(square,&t) {neighbors.insert(next);}
                }
            }}
        }
        if !neighbors.is_subset(&known) {return false;}
        directed_edges+=neighbors.len();
    }
    directed_edges%2==0 && directed_edges/2==proof.undirected_edges
}

#[cfg(test)]
mod component_tests {
    use super::*;
    #[test]
    fn latin_component_is_closed_and_connected_in_all_order_four_squares() {
        let root=LatinSquare::new(4,(0..16).map(|i|((i/4+i%4)%4)as u8).collect()).unwrap();
        let ComponentOutcome::Complete(proof)=trade_component(&root,576) else{panic!("complete graph");};
        assert_eq!((proof.members.len(),proof.undirected_edges),(576,3456));
        assert!(verify_trade_component(&root,&proof));
        assert_eq!(trade_component(&root,575),ComponentOutcome::Unknown{discovered:575});
        assert_eq!(trade_component(&root,0),ComponentOutcome::Unknown{discovered:0});
        let mut altered=proof.clone();
        altered.undirected_edges+=1;
        assert!(!verify_trade_component(&root,&altered));
        let mut altered=proof.clone();
        altered.members.pop();
        altered.parents.pop();
        assert!(!verify_trade_component(&root,&altered));
        let mut altered=proof.clone();
        altered.parents[1].as_mut().unwrap().prior=1;
        assert!(!verify_trade_component(&root,&altered));
    }
    #[test]
    fn latin_component_order_one_and_three_are_exact() {
        for (n,count) in [(1,1),(2,2),(3,12)] {
            let root=LatinSquare::new(n,(0..n*n).map(|i|((i/n+i%n)%n)as u8).collect()).unwrap();
            let ComponentOutcome::Complete(proof)=trade_component(&root,count) else {panic!();};
            assert_eq!(proof.members.len(),count);
            assert!(verify_trade_component(&root,&proof));
        }
        let root=LatinSquare::new(5,(0..25).map(|i|((i/5+i%5)%5)as u8).collect()).unwrap();
        assert_eq!(trade_component(&root,576),ComponentOutcome::Invalid);
    }
}

const COMPONENT_HEADER:&str="LATIN-TRADE-COMPONENT-1";

/// Canonical detached finite mathematical component certificate. The root
/// is always the first record; consumers must supply their expected root.
pub fn encode_trade_component(proof:&TradeComponent) -> Option<String> {
    use std::fmt::Write;
    let root=proof.members.first()?;
    if !verify_trade_component(root,proof) {return None;}
    let mut out=String::new();
    writeln!(out,"{}",COMPONENT_HEADER).ok()?;
    writeln!(out,"{}, {}, {}",root.n,proof.members.len(),proof.undirected_edges).ok()?;
    for (square,parent) in proof.members.iter().zip(&proof.parents) {
        let symbols:String=square.cells.iter().map(|&c|char::from(b'0'+c)).collect();
        match parent {
            None => writeln!(out,"{}|-",symbols).ok()?,
            Some(p)=>{
                let axis=if p.movement.axis==TradeAxis::Row {"R"}else{"C"};
                let cols=p.movement.trade.columns.iter().map(usize::to_string).collect::<Vec<_>>().join(",");
                writeln!(out,"{}|{},{},{},{},{}",symbols,p.prior,axis,
                    p.movement.trade.first,p.movement.trade.second,cols).ok()?;
            }
        }
    }
    Some(out)
}

fn canonical_natural(s:&str) -> Option<usize> {
    if s.is_empty() || (s.len()>1&&s.starts_with('0')) || !s.bytes().all(|b|b.is_ascii_digit()) {return None;}
    s.parse().ok()
}

/// Reject malformed, noncanonical, incomplete and false detached records.
/// No result is accepted on the strength of a producer-generated tree alone.
pub fn decode_trade_component(root:&LatinSquare,text:&str) -> Option<TradeComponent> {
    if text.len()>100_000||!text.ends_with('\n')||root.n>4{return None;}
    let mut lines=text.lines();
    if lines.next()?!=COMPONENT_HEADER{return None;}
    let header:Vec<_>=lines.next()?.split(", ").collect();
    if header.len()!=3{return None;}
    let n=canonical_natural(header[0])?;
    let count=canonical_natural(header[1])?;
    let edges=canonical_natural(header[2])?;
    if n!=root.n||!(1..=576).contains(&count){return None;}
    let mut members=Vec::with_capacity(count);
    let mut parents=Vec::with_capacity(count);
    for i in 0..count {
        let (grid,encoded)=lines.next()?.split_once('|')?;
        if grid.len()!=n*n||!grid.bytes().all(|b|b.is_ascii_digit()){return None;}
        members.push(LatinSquare::new(n,grid.bytes().map(|b|b-b'0').collect())?);
        if i==0 {
            if encoded!="-"{return None;}
            parents.push(None);
        }else{
            let fields:Vec<_>=encoded.split(',').collect();
            if fields.len()<5{return None;}
            let prior=canonical_natural(fields[0])?;
            let axis=match fields[1] {"R"=>TradeAxis::Row,"C"=>TradeAxis::Column,_=>return None};
            let first=canonical_natural(fields[2])?;
            let second=canonical_natural(fields[3])?;
            let columns=fields[4..].iter().map(|s|canonical_natural(s)).collect::<Option<Vec<_>>>()?;
            parents.push(Some(TradeParent{prior,movement:AxisTrade{axis,trade:RowTrade{first,second,columns}}}));
        }
    }
    if lines.next().is_some(){return None;}
    let p=TradeComponent{members,parents,undirected_edges:edges};
    if p.members.first()!=Some(root)||encode_trade_component(&p).as_deref()!=Some(text){return None;}
    Some(p)
}

#[cfg(test)]
mod component_codec_tests {
    use super::*;
    #[test]
    fn latin_component_canonical_detached_replay_rejects_modified_records() {
        let root=LatinSquare::new(3,(0..9).map(|i|((i/3+i%3)%3)as u8).collect()).unwrap();
        let ComponentOutcome::Complete(proof)=trade_component(&root,12) else {panic!()};
        let text=encode_trade_component(&proof).unwrap();
        assert_eq!(decode_trade_component(&root,&text),Some(proof.clone()));
        assert!(decode_trade_component(&root,&text.replace("3, 12,","03, 12,")).is_none());
        assert!(decode_trade_component(&root,&text.replace("012120201|-","012201120|-")).is_none());
        assert!(decode_trade_component(&root,&text.replace(",R,",",X,")).is_none());
        assert!(decode_trade_component(&root,&text.trim_end()).is_none());
        let bad=format!("{}\n",text);
        assert!(decode_trade_component(&root,&bad).is_none());
        let mut forged=proof;
        forged.undirected_edges+=1;
        assert!(encode_trade_component(&forged).is_none());
    }
}
