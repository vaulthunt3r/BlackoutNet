//! Startup progress is retained after completion, including cleanup after failure.
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Status { Waiting, Active, Done, Skipped, Failed }
#[derive(Clone, Serialize, Deserialize)]
pub struct Step { pub label: String, pub status: Status, pub detail: String }
#[derive(Clone, Serialize, Deserialize)]
pub struct Startup { pub steps: Vec<Step>, pub finished: bool, pub error: Option<String> }
impl Default for Startup {
    fn default() -> Self {
        let mut result=Self { steps:["Check adapter","Prepare adapter","Restore Wi-Fi","Start network","Result"].into_iter().map(|label|Step{label:label.into(),status:Status::Waiting,detail:String::new()}).collect(), finished:false,error:None };
        result.update(0,Status::Active,"Checking the selected Wi-Fi adapter.".into());result
    }
}
impl Startup {
    pub fn update(&mut self, index:usize, status:Status, detail:String) {
        if self.finished || index>=self.steps.len(){return}
        if status==Status::Active {
            for prior in &mut self.steps[..index] {
                if prior.status==Status::Active {prior.status=Status::Done;}
                else if prior.status==Status::Waiting {prior.status=Status::Skipped;}
            }
        }
        self.steps[index].status=status;
        self.steps[index].detail=detail;
    }
    pub fn finish(&mut self, error:Option<String>) {
        for step in &mut self.steps {
            if step.status==Status::Active {step.status=if error.is_some(){Status::Failed}else{Status::Done};}
            if step.status==Status::Waiting {step.status=Status::Skipped;}
        }
        self.steps[4].status=if error.is_some(){Status::Failed}else{Status::Done};
        self.steps[4].detail=error.clone().unwrap_or_else(||"Network is running on the selected adapter.".into());
        self.error=error;self.finished=true;
    }
}
#[cfg(test)]
mod tests {
 use super::*;
 #[test] fn successful_cleanup_does_not_hide_preparation_failure(){
  let mut p=Startup::default();p.update(1,Status::Active,"Preparing".into());p.update(1,Status::Failed,"Driver refused".into());p.update(2,Status::Active,"Restoring".into());p.update(2,Status::Done,"Restored".into());p.finish(Some("Startup cancelled".into()));
  assert_eq!(p.steps[1].status,Status::Failed);assert_eq!(p.steps[2].status,Status::Done);assert_eq!(p.steps[3].status,Status::Skipped);assert_eq!(p.steps[4].status,Status::Failed);
 }
 #[test] fn fast_start_marks_unneeded_recovery_as_skipped(){
  let mut p=Startup::default();p.update(3,Status::Active,"Starting".into());p.finish(None);
  assert_eq!(p.steps[0].status,Status::Done);assert_eq!(p.steps[1].status,Status::Skipped);assert_eq!(p.steps[2].status,Status::Skipped);assert_eq!(p.steps[3].status,Status::Done);assert_eq!(p.steps[4].status,Status::Done);
 }
}
