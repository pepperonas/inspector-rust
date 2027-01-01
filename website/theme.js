// Pre-paint theme boot (CSP-safe external script).
// celox corporate design defaults to light; remembers an explicit dark toggle.
(function () {
  var t = 'light';
  try {
    var saved = localStorage.getItem('ir-theme');
    if (saved === 'dark' || saved === 'light') t = saved;
  } catch (e) { /* private mode */ }
  document.documentElement.setAttribute('data-theme', t);
  document.documentElement.classList.add('js');
})();
