//! Windows Search's index, asked through ADO, the documented way in
//! (`Search.CollatorDSO`). Everything is late bound, like a script would do.
use super::MediaRuntime;
use windows::core::{Interface, BSTR, GUID, PCWSTR};
use windows::Win32::System::Com::{
    CLSIDFromProgID, CoCreateInstance, IDispatch, CLSCTX_INPROC_SERVER, DISPATCH_FLAGS,
    DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT, DISPPARAMS,
};
use windows::Win32::System::Ole::DISPID_PROPERTYPUT;
use windows::Win32::System::Variant::VARIANT;

const PROVIDER: &str = "Provider=Search.CollatorDSO;Extended Properties='Application=Windows';";
/// Seconds; the list has moved on by then.
const PATIENCE: i32 = 2;

struct Object(IDispatch);

impl Object {
    fn create(name: &str) -> windows::core::Result<Self> {
        let name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let class = CLSIDFromProgID(PCWSTR(name.as_ptr()))?;
            CoCreateInstance(&class, None, CLSCTX_INPROC_SERVER).map(Self)
        }
    }

    /// `arguments` in the order they are written.
    fn invoke(
        &self,
        member: &str,
        flags: DISPATCH_FLAGS,
        mut arguments: Vec<VARIANT>,
    ) -> windows::core::Result<VARIANT> {
        let name: Vec<u16> = member.encode_utf16().chain(std::iter::once(0)).collect();
        // COM takes them last first.
        arguments.reverse();
        let mut put = DISPID_PROPERTYPUT;
        let named = flags == DISPATCH_PROPERTYPUT;
        let parameters = DISPPARAMS {
            rgvarg: arguments.as_mut_ptr(),
            rgdispidNamedArgs: if named {
                &mut put
            } else {
                std::ptr::null_mut()
            },
            cArgs: arguments.len() as u32,
            cNamedArgs: u32::from(named),
        };
        let mut result = VARIANT::default();
        unsafe {
            let mut id = 0;
            self.0
                .GetIDsOfNames(&GUID::zeroed(), &PCWSTR(name.as_ptr()), 1, 0, &mut id)?;
            self.0.Invoke(
                id,
                &GUID::zeroed(),
                0,
                flags,
                &parameters,
                Some(&mut result),
                None,
                None,
            )?;
        }
        Ok(result)
    }
}

/// The first two columns of a statement's rows, as text.
pub(crate) fn index_rows(statement: &str) -> Result<Vec<(String, String)>, String> {
    let _runtime = MediaRuntime::new();
    let read = || -> windows::core::Result<Vec<(String, String)>> {
        let connection = Object::create("ADODB.Connection")?;
        for limit in ["ConnectionTimeout", "CommandTimeout"] {
            connection.invoke(limit, DISPATCH_PROPERTYPUT, vec![PATIENCE.into()])?;
        }
        connection.invoke("Open", DISPATCH_METHOD, vec![BSTR::from(PROVIDER).into()])?;
        let answer = connection.invoke(
            "Execute",
            DISPATCH_METHOD,
            vec![BSTR::from(statement).into()],
        )?;
        let rows = Object(IDispatch::try_from(&answer)?.cast()?);
        let empty = rows.invoke("EOF", DISPATCH_PROPERTYGET, Vec::new())?;
        let mut out = Vec::new();
        if !bool::try_from(&empty)? {
            // adClipString: every row in one text, split by characters a file
            // name can never hold.
            let text = rows.invoke(
                "GetString",
                DISPATCH_METHOD,
                vec![
                    2i32.into(),
                    (-1i32).into(),
                    BSTR::from("|").into(),
                    BSTR::from("\n").into(),
                    BSTR::from("").into(),
                ],
            )?;
            let text = BSTR::try_from(&text)?.to_string();
            out = text
                .lines()
                .filter_map(|row| row.split_once('|'))
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect();
        }
        let _ = connection.invoke("Close", DISPATCH_METHOD, Vec::new());
        Ok(out)
    };
    read().map_err(|error| error.message())
}
