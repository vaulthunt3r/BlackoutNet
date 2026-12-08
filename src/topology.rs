//! Read-only PnP ancestry check: a capability flag does not select a physical NIC.
use std::{
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Devices::DeviceAndDriverInstallation::*,
        Foundation::{ERROR_NO_MORE_ITEMS, GetLastError},
        System::Registry::*,
    },
    core::{GUID, w},
};

struct DeviceSet(HDEVINFO);
impl Drop for DeviceSet {
    fn drop(&mut self) {
        unsafe {
            SetupDiDestroyDeviceInfoList(self.0);
        }
    }
}
struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}

fn descendant_of(mut child: u32, parent: u32, mut next: impl FnMut(u32) -> Option<u32>) -> bool {
    if child == parent {
        return false;
    }
    let mut seen = vec![child];
    for _ in 0..16 {
        let Some(node) = next(child) else {
            return false;
        };
        if seen.contains(&node) {
            return false;
        }
        if node == parent {
            return true;
        }
        seen.push(node);
        child = node;
    }
    false
}

pub(crate) struct Node {
    pub guid: String,
    pub instance: String,
    pub devinst: u32,
}
pub(crate) fn nodes() -> Result<Vec<Node>, String> {
    let class = GUID::from_u128(0x4d36e972_e325_11ce_bfc1_08002be10318);
    let raw = unsafe { SetupDiGetClassDevsW(&class, null(), null_mut(), DIGCF_PRESENT) };
    if raw == -1 {
        return Err("Could not read the Windows network device tree.".into());
    }
    let set = DeviceSet(raw);
    let mut nodes = Vec::new();
    for index in 0..4096 {
        let mut info = SP_DEVINFO_DATA {
            cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
            ..Default::default()
        };
        if unsafe { SetupDiEnumDeviceInfo(set.0, index, &mut info) } == 0 {
            if unsafe { GetLastError() } == ERROR_NO_MORE_ITEMS {
                break;
            }
            return Err("Could not enumerate Windows network devices.".into());
        }
        let raw_key = unsafe {
            SetupDiOpenDevRegKey(
                set.0,
                &info,
                DICS_FLAG_GLOBAL,
                0,
                DIREG_DRV,
                KEY_QUERY_VALUE,
            )
        };
        if raw_key as isize == -1 {
            continue;
        }
        let key = Key(raw_key);
        let mut value = [0u16; 80];
        let mut bytes = size_of_val(&value) as u32;
        let code = unsafe {
            RegGetValueW(
                key.0,
                null(),
                w!("NetCfgInstanceId"),
                RRF_RT_REG_SZ,
                null_mut(),
                value.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        if code != 0 || bytes < 2 || bytes as usize > size_of_val(&value) || bytes % 2 != 0 {
            continue;
        }
        let value = &value[..bytes as usize / 2];
        let Some(end) = value.iter().position(|&v| v == 0) else {
            continue;
        };
        let id = String::from_utf16_lossy(&value[..end]);
        let id = id.trim_matches(['{', '}']);
        let mut instance = [0u16; 1024];
        if unsafe { SetupDiGetDeviceInstanceIdW(set.0, &info, instance.as_mut_ptr(), instance.len() as u32, null_mut()) } == 0 { continue; }
        let end = instance.iter().position(|&c| c == 0).unwrap_or(instance.len());
        nodes.push(Node { guid: id.to_owned(), instance: String::from_utf16_lossy(&instance[..end]), devinst: info.DevInst });
    }
    Ok(nodes)
}
pub(crate) fn is_child(child: u32, parent: u32) -> bool {
    descendant_of(child, parent, |node| {
        let mut parent = 0;
        (unsafe { CM_Get_Parent(&mut parent, node, 0) } == CR_SUCCESS).then_some(parent)
    })
}
pub fn verify_hosted_parent(selected: &str, hosted: &str) -> Result<(), String> {
    let nodes = nodes()?;
    let physical_nodes: Vec<_> = nodes.iter().filter(|n| n.guid.eq_ignore_ascii_case(selected)).map(|n| n.devinst).collect();
    let hosted_nodes: Vec<_> = nodes.iter().filter(|n| n.guid.eq_ignore_ascii_case(hosted)).map(|n| n.devinst).collect();
    if physical_nodes.len() != 1 || hosted_nodes.len() != 1 {
        return Err(
            "Could not reliably match the access point to the selected adapter. Startup cancelled."
                .into(),
        );
    }
    let correct = is_child(hosted_nodes[0], physical_nodes[0]);
    if !correct {
        return Err("Windows created the access point on a different adapter. Startup cancelled to protect the primary connection.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_other_nic_even_with_shared_bus_ancestor() {
        let tree = |node| match node {
            10 => Some(2),
            20 => Some(3),
            2 | 3 => Some(1),
            _ => None,
        };
        assert!(descendant_of(10, 2, tree));
        assert!(!descendant_of(10, 3, tree));
        assert!(!descendant_of(20, 2, tree));
        assert!(!descendant_of(2, 2, tree));
    }
    #[test]
    fn rejects_removed_devices_and_cycles() {
        assert!(!descendant_of(10, 2, |_| None));
        assert!(!descendant_of(10, 2, |node| Some(if node == 10 {
            11
        } else {
            10
        })));
    }
}
