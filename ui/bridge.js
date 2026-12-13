(() => {
    const pending = new Map();
    let counter = 0;
    window.rustce = (action, params) => new Promise((resolve, reject) => {
        const id = ++counter;
        const body = JSON.stringify({id, action, params});
        if (pending.size >= 8 || new TextEncoder().encode(body).length > 16777216) {
            reject(new Error('Input exceeds 16 MiB or queue is full.'));
            return;
        }
        pending.set(id, {resolve, reject});
        try { window.ipc.postMessage(body); }
        catch (e) { pending.delete(id); reject(e); }
    });
    window.onRustceResponse = ({id, error, result}) => {
        const ticket = pending.get(id);
        if (!ticket) return;
        pending.delete(id);
        if (error) ticket.reject(new Error(error)); else ticket.resolve(result);
    };
})();
