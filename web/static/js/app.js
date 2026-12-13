// Handle snipe card rendering via htmx
document.body.addEventListener('htmx:afterSwap', function(evt) {
    if (evt.detail.target.id === 'snipes-list') {
        // Re-render after htmx swap if needed
        console.log('Snipes list updated');
    }
});

// Handle delete snipe
async function deleteSnipe(auctionId) {
    if (!confirm('Cancel this snipe?')) return;

    try {
        const resp = await fetch(`/api/snipes/${auctionId}`, { method: 'DELETE' });
        if (resp.ok) {
            // Refresh the list
            htmx.ajax('GET', '/snipes', { target: '#snipes-list' });
        } else {
            alert('Failed to cancel snipe');
        }
    } catch (e) {
        alert('Error: ' + e.message);
    }
}

// Handle new snipe form submission
document.querySelector('#new-snipe-modal form')?.addEventListener('submit', async function(e) {
    e.preventDefault();

    const formData = new FormData(this);
    const data = {
        auction_id: formData.get('auction_id'),
        bid: parseFloat(formData.get('bid')),
        description: formData.get('description') || ''
    };

    try {
        const resp = await fetch('/api/snipes', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify(data)
        });

        if (resp.ok) {
            document.getElementById('new-snipe-modal').close();
            htmx.ajax('GET', '/snipes', { target: '#snipes-list' });
        } else {
            const error = await resp.text();
            alert('Failed to schedule snipe: ' + error);
        }
    } catch (e) {
        alert('Error: ' + e.message);
    }
});