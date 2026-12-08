//! Register and release the one opt-in global shortcut on its owning Windows thread.
use blackoutnet::shortcuts::Binding;
use std::sync::{Arc, Mutex, mpsc};
use windows_sys::Win32::{System::Threading::GetCurrentThreadId, UI::{Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT}, WindowsAndMessaging::*}};

const UPDATE: u32 = WM_APP + 73;
#[derive(Clone, Default, serde::Serialize)]
pub struct Status { pub active: Option<Binding>, pub error: Option<String> }
enum Command { Set(Option<Binding>,mpsc::Sender<Result<(),String>>), Stop }
struct Inner { sender:mpsc::Sender<Command>, thread_id:u32, status:Arc<Mutex<Status>>, thread:Mutex<Option<std::thread::JoinHandle<()>>> }
#[derive(Clone)]
pub struct Service(Arc<Inner>);
impl Service {
    pub fn new(activate:impl Fn(Binding)+Send+'static)->Result<Self,String>{
        let (sender,receiver)=mpsc::channel();
        let (ready_tx,ready_rx)=mpsc::sync_channel(1);
        let status=Arc::new(Mutex::new(Status::default()));
        let worker_status=status.clone();
        let thread=std::thread::spawn(move||unsafe{
            let mut msg:MSG=std::mem::zeroed();
            PeekMessageW(&mut msg,std::ptr::null_mut(),0,0,PM_NOREMOVE);
            if ready_tx.send(GetCurrentThreadId()).is_err(){return;}
            let mut current:Option<(i32,Binding)>=None;
            'messages: while GetMessageW(&mut msg,std::ptr::null_mut(),0,0)>0 {
                if msg.message==WM_HOTKEY && let Some((id,binding))=&current && *id as usize==msg.wParam {activate(binding.clone());}
                if msg.message!=UPDATE {continue;}
                while let Ok(command)=receiver.try_recv(){
                    match command {
                        Command::Stop=>break 'messages,
                        Command::Set(binding,reply)=>{
                            let result=replace(&mut current,binding);
                            *worker_status.lock().unwrap()=Status{active:current.as_ref().map(|(_,b)|b.clone()),error:result.as_ref().err().cloned()};
                            let _=reply.send(result);
                        }
                    }
                }
            }
            if let Some((id,_))=current {UnregisterHotKey(std::ptr::null_mut(),id);}
        });
        let thread_id=ready_rx.recv().map_err(|_|"Could not initialize global keyboard shortcuts.")?;
        Ok(Self(Arc::new(Inner{sender,thread_id,status,thread:Mutex::new(Some(thread))})))
    }
    pub fn set(&self,binding:Option<Binding>)->Result<(),String>{
        if let Some(b)=&binding {b.validate(true)?;}
        let (tx,rx)=mpsc::channel();
        self.0.sender.send(Command::Set(binding,tx)).map_err(|_|"The global shortcut service stopped.")?;
        if unsafe{PostThreadMessageW(self.0.thread_id,UPDATE,0,0)}==0 {return Err("Could not update the global shortcut.".into());}
        rx.recv().map_err(|_|"The global shortcut service stopped.".to_string())?
    }
    pub fn status(&self)->Status{self.0.status.lock().unwrap().clone()}
}
// Register the new binding first: a conflict must leave the working shortcut intact.
unsafe fn replace(current:&mut Option<(i32,Binding)>,next:Option<Binding>)->Result<(),String>{
    if current.as_ref().map(|(_,b)|b)==next.as_ref(){return Ok(());}
    if let Some(binding)=next {
        binding.validate(true)?;
        let id=if current.as_ref().is_some_and(|(id,_)|*id==1){2}else{1};
        if unsafe{RegisterHotKey(std::ptr::null_mut(),id,binding.modifiers()|MOD_NOREPEAT,binding.virtual_key().unwrap())}==0 {
            return Err("This global combination is unavailable or already used by another app. Choose another combination.".into());
        }
        if let Some((old,_))=current.as_ref(){unsafe{UnregisterHotKey(std::ptr::null_mut(),*old);}}
        *current=Some((id,binding));
    } else if let Some((id,_))=current.take(){unsafe{UnregisterHotKey(std::ptr::null_mut(),id);}}
    Ok(())
}
impl Drop for Inner {
    fn drop(&mut self){
        let _=self.sender.send(Command::Stop);
        unsafe{PostThreadMessageW(self.thread_id,UPDATE,0,0);}
        if let Some(thread)=self.thread.lock().unwrap().take(){let _=thread.join();}
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registration_conflicts_release_and_dispatch(){
        let (events,received)=mpsc::channel();
        let first=Service::new(move|_|{let _=events.send(());}).unwrap();
        let mut chosen=None;
        for n in 6..=11 {
            let b=Binding{code:format!("F{n}"),ctrl:true,alt:true,shift:true};
            if first.set(Some(b.clone())).is_ok(){chosen=Some(b);break;}
        }
        let chosen=chosen.expect("One test shortcut must be free");
        let second=Service::new(|_|{}).unwrap();
        assert!(second.set(Some(chosen.clone())).is_err());
        assert!(second.status().active.is_none());
        assert_eq!(first.status().active,Some(chosen.clone()));
        let alternative=(6..=11).map(|n|Binding{code:format!("F{n}"),ctrl:true,alt:true,shift:true})
            .find(|b|second.set(Some(b.clone())).is_ok()).expect("A second test shortcut must be free");
        assert!(second.set(Some(chosen.clone())).is_err());
        assert_eq!(second.status().active,Some(alternative));
        second.set(None).unwrap();
        // Post only to our own test queue. No keyboard input is sent to the desktop.
        unsafe{PostThreadMessageW(first.0.thread_id,WM_HOTKEY,1,0);}
        received.recv_timeout(std::time::Duration::from_secs(1)).unwrap();
        first.set(None).unwrap();
        assert!(second.set(Some(chosen.clone())).is_ok());
        drop(second);
        assert!(first.set(Some(chosen)).is_ok());
    }
}
