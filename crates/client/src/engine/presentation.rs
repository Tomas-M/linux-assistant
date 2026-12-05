use super::*;

/// Local display metadata never changes the protocol transcript or gets sent to the model.
impl Engine {
    /// Keep native tool calls in one task, with an independent record for a resumed failed attempt.
    pub(super) fn begin_activity(&self,start:usize) {
        self.live.0.send_modify(|view| {
            let runs=view["runs"].as_array_mut().unwrap();
            if runs.last().is_some_and(|run|run["finished_at"].is_null()) { return; }
            let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
            runs.push(json!({"id":self.session.request.as_ref().map(|request|request.task_id),"start":start,"end":start,"started_at":now,"finished_at":null,"error":null,"partial":"","summaries":[],"credits":null}));
        });
    }

    /// Each completion reports the cumulative task charge, so retries never add it twice.
    pub(super) fn record_credits(&self,credits:Option<i64>) {
        self.live.0.send_modify(|view| {
            if let Some(run)=view["runs"].as_array_mut().unwrap().last_mut().filter(|run|run["finished_at"].is_null()) { run["credits"]=json!(credits); }
        });
    }

    /// Save a real completion time and any interrupted preview before the next queued task replaces it.
    pub fn finish_activity(&self,error:Option<String>)->Result<()> {
        self.live.0.send_modify(|view| {
            let partial=if error.is_some() { view["activity"]["progress"]["text"].as_str().unwrap_or_default().to_owned() } else { String::new() };
            let summaries=if error.is_some() { view["activity"]["progress"]["summaries"].as_array().cloned().unwrap_or_default() } else { vec![] };
            let Some(run)=view["runs"].as_array_mut().unwrap().last_mut().filter(|run|run["finished_at"].is_null()) else { return; };
            run["end"]=json!(self.session.messages.len());
            run["finished_at"]=json!(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64);
            run["error"]=json!(if self.controls.stopped.load(Ordering::SeqCst) { Some("Stopped by you".to_owned()) } else { error });
            run["partial"]=json!(partial);
            run["summaries"]=json!(summaries);
        });
        self.publish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Command waits and completed turns retain context; only a fresh conversation clears it.
    #[tokio::test]
    async fn context_usage_survives_activity_and_resets_with_chat()->Result<()> {
        let mut engine=Engine::open("http://127.0.0.1:8787").await?;
        let context=protocol::ContextUsage { tokens:64000,limit:Some(128000) };
        engine.live.activity("Thinking…",Some(protocol::Progress { context:Some(context.clone()),..Default::default() }));
        engine.live.activity("Running command…",None);
        engine.live.activity("Thinking…",Some(Default::default()));
        assert_eq!(engine.live.0.borrow()["context"],json!(context));
        engine.live.activity("Thinking…",Some(protocol::Progress { context:Some(protocol::ContextUsage { tokens:8000,limit:context.limit }),..Default::default() }));
        assert_eq!(engine.live.0.borrow()["context"]["tokens"],8000);
        engine.new_chat().await?;
        assert!(engine.live.0.borrow()["context"].is_null());
        Ok(())
    }

    /// Stopping retains the preview only in local presentation state, without contaminating future model input.
    #[tokio::test]
    async fn stopped_preview_survives_refresh_and_next_task()->Result<()> {
        let mut engine=Engine::open("http://127.0.0.1:8787").await?;
        engine.session.messages.push(Message { attachments:None, role:Role::User,text:"Check the logs".into() });
        engine.begin_activity(0);
        engine.live.activity("Checking logs…",Some(protocol::Progress { text:"Partial response 世界".into(),summaries:vec![protocol::ProgressText { id:"summary".into(),item_id:"summary".into(),kind:protocol::ProgressKind::Reasoning,completed:false,data:None,text:"Looking for repeated failures.".into() }],..Default::default() }));
        engine.controls.stopped.store(true,Ordering::SeqCst);
        engine.finish_activity(Some("Stopped".into()))?;
        let run=engine.live.0.borrow()["runs"][0].clone();
        assert_eq!(run["partial"],"Partial response 世界");
        assert_eq!(run["error"],"Stopped by you");
        assert_eq!(run["summaries"][0]["text"],"Looking for repeated failures.");
        assert_eq!(run["end"],1);
        assert_eq!(engine.session.messages.len(),1);
        assert!(Engine::open("http://127.0.0.1:8787").await?.live.0.borrow()["runs"].as_array().unwrap().is_empty());
        engine.begin_activity(1);
        assert_eq!(engine.live.0.borrow()["runs"][0],run);
        assert!(engine.live.0.borrow()["runs"][1]["finished_at"].is_null());
        engine.new_chat().await?;
        assert!(Engine::open("http://127.0.0.1:8787").await?.live.0.borrow()["runs"].as_array().unwrap().is_empty());
        Ok(())
    }
}
