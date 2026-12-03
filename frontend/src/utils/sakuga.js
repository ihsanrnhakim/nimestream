export function showSakugaToast(message, variant = 'success') {
  if (typeof document === 'undefined') return;
  const existing = document.querySelector('sakuga-toast');
  if (existing) existing.remove();
  const el = document.createElement('sakuga-toast');
  el.setAttribute('message', message);
  if (variant) el.setAttribute('variant', variant);
  document.body.appendChild(el);
  if (typeof el.show === 'function') {
    el.show();
  }
}
