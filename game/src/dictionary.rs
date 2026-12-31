use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::Path;

/// Mutable prefix trie for the game's allowed words.
///
/// Child links store an index plus one; zero means that the edge is absent.
#[derive(Clone, Debug)]
pub struct Dictionary {
    nodes: Vec<Node>,
    words: usize,
}

#[derive(Clone, Debug, Default)]
struct Node {
    children: [u32; 26],
    terminal: bool,
}

impl Dictionary {
    pub fn new() -> Self {
        Self {
            nodes: vec![Node::default()],
            words: 0,
        }
    }

    /// Insert a lowercase ASCII word. Returns true only when it was new.
    pub fn insert(&mut self, word: &str) -> bool {
        let bytes = word.as_bytes();
        if bytes.is_empty() || !bytes.iter().all(u8::is_ascii_lowercase) {
            return false;
        }

        let mut node = 0usize;
        for &letter in bytes {
            let edge = (letter - b'a') as usize;
            let encoded_child = self.nodes[node].children[edge];
            if encoded_child == 0 {
                let child = u32::try_from(self.nodes.len())
                    .expect("dictionary has more than u32::MAX nodes");
                self.nodes.push(Node::default());
                self.nodes[node].children[edge] = child + 1;
                node = child as usize;
            } else {
                node = (encoded_child - 1) as usize;
            }
        }

        if self.nodes[node].terminal {
            false
        } else {
            self.nodes[node].terminal = true;
            self.words += 1;
            true
        }
    }

    pub fn contains(&self, word: &str) -> bool {
        self.prefix_node(word)
            .is_some_and(|node| self.nodes[node].terminal)
    }

    /// Return whether the trie contains this prefix, whether or not it is a word.
    pub fn has_prefix(&self, prefix: &str) -> bool {
        self.prefix_node(prefix).is_some()
    }

    fn prefix_node(&self, prefix: &str) -> Option<usize> {
        let bytes = prefix.as_bytes();
        if !bytes.iter().all(u8::is_ascii_lowercase) {
            return None;
        }

        let mut node = 0usize;
        for &letter in bytes {
            let child = self.nodes[node].children[(letter - b'a') as usize];
            if child == 0 {
                return None;
            }
            node = (child - 1) as usize;
        }
        Some(node)
    }

    pub fn from_words(words: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        let mut dictionary = Self::new();
        for word in words {
            dictionary.insert(word.as_ref());
        }
        dictionary
    }

    /// Read one word per line, trimming whitespace and normalizing to lowercase.
    /// Empty lines and lines that are not ASCII words are ignored.
    pub fn from_reader(reader: impl BufRead) -> io::Result<Self> {
        Ok(Self::from_words(read_words(reader)?))
    }

    pub fn len(&self) -> usize {
        self.words
    }

    pub fn is_empty(&self) -> bool {
        self.words == 0
    }
}

impl Default for Dictionary {
    fn default() -> Self {
        Self::new()
    }
}
/// Load nonempty lowercase ASCII words from a text file, one per line.
pub fn load_words(path: impl AsRef<Path>) -> io::Result<Vec<String>> {
    read_words(BufReader::new(File::open(path)?))
}

fn read_words(reader: impl BufRead) -> io::Result<Vec<String>> {
    reader
        .lines()
        .map(|line| line.map(|line| line.trim().to_ascii_lowercase()))
        .filter_map(|line| match line {
            Ok(word) if word.is_empty() || !word.bytes().all(|byte| byte.is_ascii_lowercase()) => {
                None
            }
            Ok(word) => Some(Ok(word)),
            Err(error) => Some(Err(error)),
        })
        .collect()
}
