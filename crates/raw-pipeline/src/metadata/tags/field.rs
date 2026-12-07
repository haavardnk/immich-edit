use kamadak_exif::{Field, In, Rational, SRational, Tag, Value};

fn primary(tag: Tag, value: Value) -> Field {
    Field {
        tag,
        ifd_num: In::PRIMARY,
        value,
    }
}

pub(crate) fn ascii(tag: Tag, text: &str) -> Field {
    primary(tag, Value::Ascii(vec![text.as_bytes().to_vec()]))
}

pub(crate) fn byte(tag: Tag, values: Vec<u8>) -> Field {
    primary(tag, Value::Byte(values))
}

pub(crate) fn short(tag: Tag, values: Vec<u16>) -> Field {
    primary(tag, Value::Short(values))
}

pub(crate) fn long(tag: Tag, values: Vec<u32>) -> Field {
    primary(tag, Value::Long(values))
}

pub(crate) fn rationals(tag: Tag, values: impl IntoIterator<Item = (u32, u32)>) -> Field {
    let values = values
        .into_iter()
        .map(|(num, denom)| Rational { num, denom })
        .collect();
    primary(tag, Value::Rational(values))
}

pub(crate) fn signed(tag: Tag, num: i32, denom: i32) -> Field {
    primary(tag, Value::SRational(vec![SRational { num, denom }]))
}

pub(crate) fn undefined(tag: Tag, bytes: Vec<u8>) -> Field {
    primary(tag, Value::Undefined(bytes, 0))
}
