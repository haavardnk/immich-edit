use kamadak_exif::{Field, Value};

pub(crate) fn text(field: &Field) -> Option<String> {
    let bytes = match &field.value {
        Value::Ascii(strings) => strings
            .iter()
            .find(|s| !s.is_empty())
            .map_or(&[][..], Vec::as_slice),
        Value::Byte(bytes) | Value::Undefined(bytes, _) => bytes.as_slice(),
        _ => return None,
    };
    Some(
        String::from_utf8_lossy(bytes)
            .trim_end_matches('\0')
            .to_string(),
    )
}

pub(super) fn unpadded(field: &Field) -> Field {
    let mut field = field.clone();
    if let Value::Ascii(strings) = &mut field.value {
        while strings.len() > 1 && strings.last().is_some_and(Vec::is_empty) {
            strings.pop();
        }
    }
    field
}

pub(crate) fn uint(field: &Field) -> Option<u32> {
    field.value.get_uint(0)
}

pub(crate) fn number(field: &Field) -> Option<(f64, f64)> {
    match &field.value {
        Value::Rational(values) => {
            let value = values.first()?;
            Some((f64::from(value.num), f64::from(value.denom)))
        }
        Value::SRational(values) => {
            let value = values.first()?;
            Some((f64::from(value.num), f64::from(value.denom)))
        }
        value => value.get_uint(0).map(|v| (f64::from(v), 1.0)),
    }
}

pub(crate) fn encoded(value: &Value, little_endian: bool) -> Option<(u16, Vec<u8>)> {
    let u16s = |v: u16| {
        if little_endian {
            v.to_le_bytes()
        } else {
            v.to_be_bytes()
        }
    };
    let u32s = |v: u32| {
        if little_endian {
            v.to_le_bytes()
        } else {
            v.to_be_bytes()
        }
    };
    let u64s = |v: u64| {
        if little_endian {
            v.to_le_bytes()
        } else {
            v.to_be_bytes()
        }
    };
    Some(match value {
        Value::Byte(v) => (1, v.clone()),
        Value::Ascii(strings) => (
            2,
            strings
                .iter()
                .flat_map(|s| s.iter().copied().chain([0]))
                .collect(),
        ),
        Value::Short(v) => (3, v.iter().flat_map(|&x| u16s(x)).collect()),
        Value::Long(v) => (4, v.iter().flat_map(|&x| u32s(x)).collect()),
        Value::Rational(v) => (
            5,
            v.iter()
                .flat_map(|r| u32s(r.num).into_iter().chain(u32s(r.denom)))
                .collect(),
        ),
        Value::SByte(v) => (6, v.iter().map(|&x| x.cast_unsigned()).collect()),
        Value::Undefined(v, _) => (7, v.clone()),
        Value::SShort(v) => (8, v.iter().flat_map(|&x| u16s(x.cast_unsigned())).collect()),
        Value::SLong(v) => (9, v.iter().flat_map(|&x| u32s(x.cast_unsigned())).collect()),
        Value::SRational(v) => (
            10,
            v.iter()
                .flat_map(|r| {
                    u32s(r.num.cast_unsigned())
                        .into_iter()
                        .chain(u32s(r.denom.cast_unsigned()))
                })
                .collect(),
        ),
        Value::Float(v) => (11, v.iter().flat_map(|&x| u32s(x.to_bits())).collect()),
        Value::Double(v) => (12, v.iter().flat_map(|&x| u64s(x.to_bits())).collect()),
        Value::Unknown(..) => return None,
    })
}
