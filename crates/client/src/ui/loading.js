'use strict';
// Poll only the local bridge while startup downloads run independently of the browser.
async function pollInterface()
{
    try
    {
        const response=await fetch('/api/ui',{signal:AbortSignal.timeout(3000)});
        if (response.ok)
        {
            const state=await response.json();
            if (state.ready) { location.replace('/'); return; }
            document.getElementById('error').textContent=state.error || '';
            document.getElementById('error').hidden=!state.error;
            document.getElementById('retry').hidden=!state.error;
            document.getElementById('retry').disabled=false;
        }
    }
    catch { /* The same local service may still be starting or restarting. */ }
    setTimeout(pollInterface,500);
}
document.getElementById('retry').addEventListener('click',async event=>
{
    event.currentTarget.disabled=true;
    try { await fetch('/api/configuration/retry',{method:'POST'}); }
    catch { /* Polling resumes when the local bridge responds. */ }
});
pollInterface();
