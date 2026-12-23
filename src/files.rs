pub const LIMIT: usize = 128;
pub fn merge<T: PartialEq>(files: &mut Vec<T>, batch: Vec<T>) -> Option<usize> {
    let before = files.len();
    let mut focus = None;
    for file in batch {
        if let Some(i) = files.iter().position(|f| f == &file) {
            focus.get_or_insert(i);
        } else if files.len() == LIMIT {
            files.truncate(before);
            return None;
        } else {
            focus = Some(files.len());
            files.push(file);
        }
    }
    focus
}

#[cfg(test)]
mod tests {
    use super::{LIMIT, merge};

    #[test]
    fn merge_keeps_order_and_focuses_duplicates() {
        let mut files = vec![1, 2];
        assert_eq!(merge(&mut files, vec![3, 1, 3]), Some(2));
        assert_eq!(files, [1, 2, 3]);
        assert_eq!(merge(&mut files, vec![2]), Some(1));
        assert_eq!(files, [1, 2, 3]);
    }

    #[test]
    fn merge_rejects_an_overflowing_batch_as_a_whole() {
        let mut files: Vec<usize> = (0..LIMIT - 1).collect();
        assert_eq!(merge(&mut files, vec![900, 901]), None);
        assert_eq!(files.len(), LIMIT - 1);
        assert_eq!(merge(&mut files, vec![900]), Some(LIMIT - 1));
        assert_eq!(merge(&mut files, vec![901]), None);
        assert_eq!(merge(&mut files, vec![0]), Some(0));
        assert_eq!(files.len(), LIMIT);
    }
}
