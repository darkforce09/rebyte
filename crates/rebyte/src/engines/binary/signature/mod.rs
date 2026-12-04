//! Where a function's arguments and result live, from its undecorated declaration.

use std::collections::HashMap;

#[cfg(test)]
mod tests;

/// The most bytes a stand-in call writes through one argument that points at the stack.
pub const WIDEST_STACK_WRITE: u8 = 24;

/// How a value travels: an integer or pointer, a float, or an aggregate passed by hidden pointer.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SlotKind {
    #[default]
    None,
    Int,
    Float,
    Aggregate,
}

/// One argument or result slot: its kind and width in bits.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Slot {
    pub kind: SlotKind,
    pub bits: u32,
}

/// A function's shape: its result and its argument slots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub result: Slot,
    pub slots: Vec<Slot>,
    /// Maximum byte length a stubbed call should write through each slot when it points
    /// onto the stack: 8 for pointer-to-pointer / ref-to-pointer `T**`/`T*&`, the size of the
    /// object the slot's type names where [`ObjectSizes`] bounds it, else 24.
    pub stack_write_caps: Vec<u8>,
    /// Per slot, whether it carries the address of the one object the callee gets or returns
    /// by value. Behind a pointer or a reference an array may stand, and the cap of such a
    /// slot covers its first element only.
    pub by_value: Vec<bool>,
    pub text: String,
}

/// Splits a parameter list on top-level commas.
fn split_parameters(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0;
    let mut start = 0;
    for (at, char) in text.char_indices() {
        match char {
            '<' | '(' => depth += 1,
            '>' | ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(text[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
    }
    if !text[start..].trim().is_empty() {
        parts.push(text[start..].trim());
    }
    if parts == ["void"] { Vec::new() } else { parts }
}

/// Strips `const`, `volatile` and `__ptr64` wherever word boundaries allow.
fn strip_qualifiers(text: &str) -> String {
    let mut out = text.to_string();
    for word in ["const", "volatile", "__ptr64"] {
        let mut from = 0;
        while let Some(at) = out[from..].find(word) {
            let at = from + at;
            let before = out[..at].chars().next_back().is_some_and(is_word);
            let after = out[at + word.len()..].chars().next().is_some_and(is_word);
            if before || after {
                from = at + word.len();
            } else {
                out.replace_range(at..at + word.len(), "");
                from = at;
            }
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_word(char: char) -> bool {
    char.is_ascii_alphanumeric() || char == '_'
}

/// The object types of a compiled unit by name: the size of each in bytes, and whether it has
/// virtual functions.
///
/// A callee writes no further through a pointer than the object behind it reaches, and a
/// stand-in call that writes further destroys what the caller keeps beside the object, at
/// another place in the game's frame than in ours. An object passed or returned by value has
/// exactly the size of its type. Behind a pointer or reference to a type with virtual functions
/// a larger derived object may stand, and a type of one byte may be an empty one, behind whose
/// pointer a callee can only write to an object of another type: neither bounds the write. Of
/// an array behind a pointer to a type that does, the first object alone is written.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ObjectSizes(HashMap<String, (u8, bool)>);

impl ObjectSizes {
    /// Notes a complete type of `size` bytes; a size of zero stands for one that is not known.
    /// Two types of one name that differ leave the name unknown.
    pub fn note(&mut self, name: &str, size: u64, has_virtuals: bool) {
        let entry = (u8::try_from(size).unwrap_or(u8::MAX), has_virtuals);
        self.0
            .entry(type_key(name))
            .and_modify(|known| {
                if *known != entry {
                    known.0 = 0;
                }
            })
            .or_insert(entry);
    }

    /// The size of the type `text` names and whether it has virtual functions, when the type is
    /// known and smaller than a stand-in call's widest write.
    fn smaller(&self, text: &str) -> Option<(u8, bool)> {
        let known = self.0.get(&type_key(text)).copied()?;
        (1..WIDEST_STACK_WRITE).contains(&known.0).then_some(known)
    }

    /// The most bytes a callee writes to an object of type `text` it got or returns by value.
    fn by_value(&self, text: &str) -> u8 {
        self.smaller(text)
            .map_or(WIDEST_STACK_WRITE, |(size, _)| size)
    }

    /// Whether a callee gets or returns an object of type `text` by value as the address of
    /// that one object (see [`one_object_by_address`]).
    fn by_address(&self, text: &str) -> bool {
        self.smaller(text)
            .is_some_and(|(size, _)| one_object_by_address(&type_key(text), u64::from(size)))
    }

    /// The most bytes a callee writes through a pointer or reference to type `text`.
    fn behind_pointer(&self, text: &str) -> u8 {
        self.smaller(text)
            .filter(|&(size, has_virtuals)| size > 1 && !has_virtuals)
            .map_or(WIDEST_STACK_WRITE, |(size, _)| size)
    }
}

/// Whether an object of the struct, class or union `name`, of `size` bytes, that a callee gets
/// or returns by value always travels as the address of that one object. One of 1, 2, 4 or 8
/// bytes may travel in a general register instead, and a vector type of the processor
/// (`__m128`) is returned in a vector register: the slot then holds something else.
pub fn one_object_by_address(name: &str, size: u64) -> bool {
    size > 0 && !matches!(size, 1 | 2 | 4 | 8) && !name.starts_with("__m")
}

/// A type's name as a declaration and a type record both spell it: without `class`, `struct`,
/// `union`, `enum`, the qualifiers, and spaces.
fn type_key(text: &str) -> String {
    const DROPPED: [&str; 7] = [
        "class", "struct", "union", "enum", "const", "volatile", "__ptr64",
    ];
    let mut key = String::with_capacity(text.len());
    let mut word = String::new();
    for char in text.chars().chain([' ']) {
        if is_word(char) {
            word.push(char);
            continue;
        }
        if !DROPPED.contains(&word.as_str()) {
            key.push_str(&word);
        }
        word.clear();
        if !char.is_whitespace() {
            key.push(char);
        }
    }
    key
}

/// Maximum bytes a stubbed callee should write through a stack-pointing argument of
/// C++ type `kind`: pointer-to-pointer (`T**`) and reference-to-pointer (`T*&`) targets
/// are 8-byte pointer slots, preventing 24-byte stub writes from clobbering adjacent
/// stack locals (such as `RStringB` beside `&key` in `FUN_140141280` calls).
pub fn pointee_stack_write_cap(kind: &str) -> u8 {
    pointee_stack_write_cap_stripped(&strip_qualifiers(kind), &ObjectSizes::default())
}

fn pointee_stack_write_cap_stripped(text: &str, sizes: &ObjectSizes) -> u8 {
    if text.contains("(__cdecl") {
        return WIDEST_STACK_WRITE;
    }
    let Some(inner) = text.strip_suffix('*').or_else(|| text.strip_suffix('&')) else {
        return WIDEST_STACK_WRITE;
    };
    let inner = inner.trim_end();
    if inner.ends_with('*') {
        return 8;
    }
    // `T&&` names the same object as `T&`.
    sizes.behind_pointer(inner.strip_suffix('&').unwrap_or(inner))
}

/// The class a member function's qualified name `name` belongs to: what stands before its last
/// `::` outside template arguments.
fn class_of(name: &str) -> Option<&str> {
    let mut depth = 0;
    let mut end = None;
    for (at, char) in name.char_indices() {
        match char {
            '<' => depth += 1,
            '>' => depth -= 1,
            ':' if depth == 0 && name[at..].starts_with("::") => end = Some(at),
            _ => {}
        }
    }
    end.map(|at| name[..at].trim())
}

/// How a value of a C++ type travels.
fn classify(kind: &str) -> Slot {
    classify_stripped(&strip_qualifiers(kind))
}

fn classify_stripped(text: &str) -> Slot {
    if text.ends_with(['*', '&']) || text.contains("(__cdecl") {
        return Slot {
            kind: SlotKind::Int,
            bits: 64,
        };
    }
    match text {
        "void" => Slot {
            kind: SlotKind::None,
            bits: 0,
        },
        "float" => Slot {
            kind: SlotKind::Float,
            bits: 32,
        },
        "double" => Slot {
            kind: SlotKind::Float,
            bits: 64,
        },
        "bool" | "char" | "signed char" | "unsigned char" => Slot {
            kind: SlotKind::Int,
            bits: 8,
        },
        "short" | "unsigned short" | "wchar_t" => Slot {
            kind: SlotKind::Int,
            bits: 16,
        },
        "int" | "unsigned int" | "long" | "unsigned long" => Slot {
            kind: SlotKind::Int,
            bits: 32,
        },
        "__int64" | "unsigned __int64" => Slot {
            kind: SlotKind::Int,
            bits: 64,
        },
        _ if text.starts_with("enum ") => Slot {
            kind: SlotKind::Int,
            bits: 32,
        },
        _ => Slot {
            kind: SlotKind::Aggregate,
            bits: 64,
        },
    }
}

impl Signature {
    /// Parses an undecorated declaration, or `None` when it is not a `__cdecl` function.
    pub fn parse(declaration: &str) -> Option<Self> {
        Self::parse_sized(declaration, &ObjectSizes::default())
    }

    /// The same, with the write through each slot bounded by the object its type names, where
    /// `sizes` knows that type.
    pub fn parse_sized(declaration: &str, sizes: &ObjectSizes) -> Option<Self> {
        let cdecl = declaration.find("__cdecl ")?;
        let pre = declaration[..cdecl].trim();
        let rest = declaration[cdecl + "__cdecl".len()..].trim_start();
        let open = rest.find('(')?;
        // The parameters run to the last `)` after which no parenthesis follows.
        let mut close = None;
        for (at, char) in rest.char_indices().rev() {
            if char == ')' && !rest[at + 1..].contains(['(', ')']) {
                close = Some(at);
                break;
            }
        }
        let parameters = rest[open + 1..close?].trim();
        let member = ["public:", "protected:", "private:"]
            .iter()
            .any(|prefix| pre.starts_with(prefix));
        let static_ = pre.split_whitespace().any(|word| word == "static");
        let mut returned = pre.to_string();
        for prefix in ["public:", "protected:", "private:"] {
            if let Some(rest) = returned.strip_prefix(prefix) {
                returned = rest.trim_start().to_string();
                break;
            }
        }
        returned = returned
            .split_whitespace()
            .filter(|word| *word != "virtual" && *word != "static")
            .collect::<Vec<_>>()
            .join(" ");
        let mut result = if returned.is_empty() {
            Slot {
                kind: SlotKind::None,
                bits: 0,
            }
        } else {
            classify(&returned)
        };
        let mut slots = Vec::new();
        let mut stack_write_caps = Vec::new();
        let mut by_value = Vec::new();
        if member && !static_ {
            slots.push(Slot {
                kind: SlotKind::Int,
                bits: 64,
            });
            let class = class_of(rest[..open].trim());
            stack_write_caps
                .push(class.map_or(WIDEST_STACK_WRITE, |class| sizes.behind_pointer(class)));
            by_value.push(false);
        }
        if result.kind == SlotKind::Aggregate {
            // The hidden pointer to the result.
            slots.push(Slot {
                kind: SlotKind::Int,
                bits: 64,
            });
            stack_write_caps.push(sizes.by_value(&returned));
            by_value.push(sizes.by_address(&returned));
            result = Slot {
                kind: SlotKind::Int,
                bits: 64,
            };
        }
        for parameter in split_parameters(parameters) {
            let stripped = strip_qualifiers(parameter);
            let slot = classify_stripped(&stripped);
            let cap = if slot.kind == SlotKind::Aggregate {
                sizes.by_value(&stripped)
            } else {
                pointee_stack_write_cap_stripped(&stripped, sizes)
            };
            slots.push(if slot.kind == SlotKind::Aggregate {
                Slot {
                    kind: SlotKind::Int,
                    bits: 64,
                }
            } else {
                slot
            });
            stack_write_caps.push(cap);
            by_value.push(slot.kind == SlotKind::Aggregate && sizes.by_address(&stripped));
        }
        Some(Self {
            result,
            slots,
            stack_write_caps,
            by_value,
            text: declaration.to_string(),
        })
    }

    /// Whether slot 0 is the implicit `this` pointer of a non-static member function.
    pub fn is_member(&self) -> bool {
        let Some(cdecl) = self.text.find("__cdecl ") else {
            return false;
        };
        let pre = self.text[..cdecl].trim();
        let member = ["public:", "protected:", "private:"]
            .iter()
            .any(|prefix| pre.starts_with(prefix));
        let static_ = pre.split_whitespace().any(|word| word == "static");
        member && !static_
    }

    /// Human-readable role/type labels aligned 1-to-1 with [`Self::slots`].
    pub fn param_labels(&self) -> Vec<String> {
        let Some(cdecl) = self.text.find("__cdecl ") else {
            return Vec::new();
        };
        let pre = self.text[..cdecl].trim();
        let rest = self.text[cdecl + "__cdecl".len()..].trim_start();
        let Some(open) = rest.find('(') else {
            return Vec::new();
        };
        let mut close = None;
        for (at, ch) in rest.char_indices().rev() {
            if ch == ')' && !rest[at + 1..].contains(['(', ')']) {
                close = Some(at);
                break;
            }
        }
        let Some(close) = close else {
            return Vec::new();
        };
        let parameters = rest[open + 1..close].trim();
        let member = ["public:", "protected:", "private:"]
            .iter()
            .any(|prefix| pre.starts_with(prefix));
        let static_ = pre.split_whitespace().any(|word| word == "static");
        let mut returned = pre.to_string();
        for prefix in ["public:", "protected:", "private:"] {
            if let Some(after) = returned.strip_prefix(prefix) {
                returned = after.trim_start().to_string();
                break;
            }
        }
        returned = returned
            .split_whitespace()
            .filter(|word| *word != "virtual" && *word != "static")
            .collect::<Vec<_>>()
            .join(" ");
        let agg_return = !returned.is_empty() && classify(&returned).kind == SlotKind::Aggregate;
        let mut labels = Vec::with_capacity(self.slots.len());
        if member && !static_ {
            labels.push("this".to_string());
        }
        if agg_return {
            labels.push(format!("ret* ({returned})"));
        }
        for param in split_parameters(parameters) {
            labels.push(strip_qualifiers(param));
        }
        labels
    }
}
