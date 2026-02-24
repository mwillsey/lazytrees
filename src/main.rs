use std::{fmt::Display, rc::Rc};

pub type VarId = u32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interval {
    pub min: i32,
    pub max: i32,
}

impl Display for Interval {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_empty() {
            write!(f, "[   ]")
        } else if self.min == self.max {
            write!(f, "{}", self.min)
        } else {
            write!(f, "[{}-{}]", self.min, self.max)
        }
    }
}

impl Interval {
    pub fn intersect(&self, other: &Interval) -> Interval {
        let min = self.min.max(other.min);
        let max = self.max.min(other.max);
        Interval { min, max }
    }

    pub fn union(&self, other: &Interval) -> Interval {
        Interval {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    fn from_singleton(k: i32) -> Interval {
        Interval { min: k, max: k }
    }

    fn empty() -> Interval {
        Interval { min: 99, max: -99 }
    }

    fn contains(&self, key: i32) -> bool {
        self.min <= key && key <= self.max
    }

    fn is_empty(&self) -> bool {
        self.min > self.max
    }
}

#[derive(Clone, Debug)]
pub struct TreeInner {
    bound: Interval,
    node: Node,
}

impl TreeInner {
    fn fmt_concat(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.node {
            Node::Concat(l, r) => {
                l.fmt_concat(f)?;
                write!(f, ", ")?;
                r.fmt_concat(f)
            }
            _ => self.fmt(f),
        }
    }
}

impl Display for TreeInner {
    // try to flatten concatenations into a single list for the sake of readability
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.node {
            Node::Intersect(l, r) => write!(f, "{}: int({}, {})", self.bound, l, r),
            Node::Concat(..) => {
                write!(f, "{}: cat(", self.bound)?;
                self.fmt_concat(f)?;
                write!(f, ")")
            }
            Node::Yes => write!(f, "{}", self.bound),
        }
    }
}

type Tree = Rc<TreeInner>;

#[derive(Clone, Debug)]
enum Node {
    Intersect(Tree, Tree),
    Concat(Tree, Tree),
    Yes,
}

#[derive(Default)]
struct Context {}

// simple helpers
impl Context {
    fn lookup(&self, tree: &Tree, key: i32) -> bool {
        match &tree.node {
            Node::Yes => tree.bound.contains(key),
            Node::Intersect(left, right) => self.lookup(left, key) && self.lookup(right, key),
            Node::Concat(left, right) => self.lookup(left, key) || self.lookup(right, key),
        }
    }

    fn yes(&self, bound: Interval) -> Tree {
        Rc::new(TreeInner {
            bound,
            node: Node::Yes,
        })
    }

    fn concat(&self, l: Tree, r: Tree) -> Tree {
        Rc::new(TreeInner {
            bound: l.bound.union(&r.bound),
            node: Node::Concat(l, r),
        })
    }

    fn intersect(&self, l: Tree, r: Tree) -> Tree {
        Rc::new(TreeInner {
            bound: l.bound.intersect(&r.bound),
            node: Node::Intersect(l, r),
        })
    }

    fn from_sorted(&self, keys: &[i32]) -> Tree {
        let leaves = keys
            .iter()
            .map(|&k| self.yes(Interval::from_singleton(k)))
            .collect::<Vec<_>>();

        self.concat_many(leaves)
    }

    // concat into a balanced tree
    fn concat_many(&self, mut leaves: Vec<Tree>) -> Tree {
        match leaves.len() {
            0 => self.yes(Interval::empty()),
            1 => leaves.pop().unwrap(),
            _ => {
                let right = leaves.split_off(leaves.len() / 2);
                let left = self.concat_many(leaves);
                let right = self.concat_many(right);
                self.concat(left, right)
            }
        }
    }
}

// the meaty stuff
impl Context {
    // do a small amount of work,
    // try to turn this tree into a yes/concat
    fn restrict(&self, tree: &Tree, bound: Interval) -> Tree {
        match &tree.node {
            Node::Yes => self.yes(tree.bound.intersect(&bound)),
            Node::Concat(l, r) => self.concat(l.clone(), r.clone()),
            Node::Intersect(l, r) => {
                let l = self.restrict(l, bound);
                let bound = l.bound;
                match &l.node {
                    Node::Concat(l1, l2) => {
                        let a = self.intersect(l1.clone(), r.clone());
                        let b = self.intersect(l2.clone(), r.clone());
                        self.concat(a, b)
                    }
                    Node::Yes => self.restrict(r, bound),
                    _ => {
                        let r = self.restrict(r, bound);
                        self.intersect(l, r)
                    }
                }
            }
        }
    }

    fn drain(&self, t: Tree) -> Vec<i32> {
        let mut result = Vec::new();
        let mut ival = t.bound.clone();
        let mut todo = vec![t];
        while let Some(t) = todo.pop() {
            println!("t = {}", t);
            let t = self.restrict(&t, ival);
            match &t.node {
                Node::Yes => {
                    println!("yes {}", t.bound);
                    result.extend(t.bound.min..=t.bound.max);
                    // move past these yielded things
                    ival.min = ival.min.max(t.bound.max + 1);
                }
                Node::Concat(l, r) => {
                    todo.push(r.clone());
                    todo.push(l.clone());
                }
                _ => todo.push(t),
            }
        }
        result
    }
}

fn main() {}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_intersect(l: &[i32], r: &[i32], expected: &[i32]) {
        let ctx = Context::default();

        let l = ctx.from_sorted(l);
        let r = ctx.from_sorted(r);

        let out = ctx.intersect(l, r);

        let result: Vec<i32> = ctx.drain(out);
        assert_eq!(result, expected);
    }

    #[test]
    fn test() {
        println!("intersect");
        test_intersect(&[1, 3, 5], &[2, 3, 6], &[2, 3]);
        println!("subset");
        test_intersect(&[1, 2, 3, 4, 5], &[3, 5], &[3, 5]);
        println!("equal");
        test_intersect(&[10, 20], &[10, 20], &[10, 20]);
        println!("disjoint");
        test_intersect(&[1, 2, 3], &[4, 5, 6], &[]);
        println!("empty");
        test_intersect(&[], &[1, 2, 3], &[]);
    }
}
