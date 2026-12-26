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
