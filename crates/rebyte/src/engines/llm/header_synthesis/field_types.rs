//! Maps Ghidra cast types to naturally aligned MSVC C++ struct field types.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct FieldType {
    pub(super) cpp: &'static str,
    pub(super) size: u64,
    pub(super) align: u64,
    pub(super) priority: u8,
}

pub(super) fn classify_ghidra_field_type(raw: &str) -> FieldType {
    let trimmed = raw.trim();
    if trimmed.ends_with('*') || trimmed.contains('*') {
        return FieldType {
            cpp: "void*",
            size: 8,
            align: 8,
            priority: 6,
        };
    }
    let normalized: String = trimmed.split_whitespace().collect::<Vec<_>>().join(" ");
    match normalized.as_str() {
        "double" => FieldType {
            cpp: "double",
            size: 8,
            align: 8,
            priority: 7,
        },
        "float" => FieldType {
            cpp: "float",
            size: 4,
            align: 4,
            priority: 7,
        },
        "longlong" | "long long" | "__int64" => FieldType {
            cpp: "long long",
            size: 8,
            align: 8,
            priority: 5,
        },
        "ulonglong" | "unsigned long long" | "undefined8" | "size_t" | "usize" | "qword"
        | "QWORD" => FieldType {
            cpp: "unsigned long long",
            size: 8,
            align: 8,
            priority: 4,
        },
        "uint" | "unsigned int" | "dword" | "DWORD" | "ulong" | "unsigned long" => FieldType {
            cpp: "unsigned int",
            size: 4,
            align: 4,
            priority: 5,
        },
        "int" | "long" | "undefined4" => FieldType {
            cpp: "int",
            size: 4,
            align: 4,
            priority: 4,
        },
        "ushort" | "unsigned short" | "word" | "WORD" | "undefined2" => FieldType {
            cpp: "unsigned short",
            size: 2,
            align: 2,
            priority: 4,
        },
        "short" => FieldType {
            cpp: "short",
            size: 2,
            align: 2,
            priority: 5,
        },
        "bool" => FieldType {
            cpp: "bool",
            size: 1,
            align: 1,
            priority: 5,
        },
        "char" => FieldType {
            cpp: "char",
            size: 1,
            align: 1,
            priority: 3,
        },
        "byte" | "uchar" | "unsigned char" | "undefined1" | "undefined" | "" => FieldType {
            cpp: "unsigned char",
            size: 1,
            align: 1,
            priority: 2,
        },
        _ => FieldType {
            cpp: "unsigned char",
            size: 1,
            align: 1,
            priority: 1,
        },
    }
}

pub(super) fn fit_field_type(preferred: FieldType, offset: u64, max_avail: u64) -> FieldType {
    if preferred.size <= max_avail && offset.is_multiple_of(preferred.align) {
        return preferred;
    }
    if max_avail >= 4 && offset.is_multiple_of(4) {
        return FieldType {
            cpp: "int",
            size: 4,
            align: 4,
            priority: 3,
        };
    }
    if max_avail >= 2 && offset.is_multiple_of(2) {
        return FieldType {
            cpp: "unsigned short",
            size: 2,
            align: 2,
            priority: 2,
        };
    }
    FieldType {
        cpp: "unsigned char",
        size: 1,
        align: 1,
        priority: 1,
    }
}
