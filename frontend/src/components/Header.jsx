import { useState, useEffect, useRef } from 'react';
import { Link, useNavigate, useLocation } from 'react-router-dom';

const navLinks = [
  { href: '/', label: 'Beranda' },
  { href: '/anime-list', label: 'Daftar Anime' },
  { href: '/jadwal-rilis', label: 'Jadwal Rilis' },
  { href: '/ongoing-anime', label: 'Anime Ongoing' },
  { href: '/complete-anime', label: 'Anime Tamat' },
  { href: '/batch-list', label: 'Download Batch' },
  { href: '/genre-list', label: 'Genre Anime' },
  { href: '/riwayat', label: 'Riwayat Nonton' },
];

export default function Header() {
  const [query, setQuery] = useState('');
  const [menuOpen, setMenuOpen] = useState(false);
  const navigate = useNavigate();
  const { pathname } = useLocation();
  const sakugaInputRef = useRef(null);

  useEffect(() => {
    const el = sakugaInputRef.current;
    if (!el) return;
    const onInput = (e) => {
      setQuery(e.target?.value ?? el.value ?? '');
    };
    const onKeyDown = (e) => {
      if (e.key === 'Enter') {
        const val = (el.value ?? query).trim();
        if (val) {
          navigate(`/search?q=${encodeURIComponent(val)}`);
          setMenuOpen(false);
        }
      }
    };
    el.addEventListener('input', onInput);
    el.addEventListener('keydown', onKeyDown);
    return () => {
      el.removeEventListener('input', onInput);
      el.removeEventListener('keydown', onKeyDown);
    };
  }, [navigate, query]);

  const handleSearch = (e) => {
    e.preventDefault();
    const val = (sakugaInputRef.current?.value ?? query).trim();
    if (val) {
      navigate(`/search?q=${encodeURIComponent(val)}`);
      setMenuOpen(false);
    }
  };

  const handleNavClick = () => setMenuOpen(false);

  return (
    <header>
      <div className="header-container">
        <Link to="/" className="logo" style={{ display: 'flex', alignItems: 'center' }}>
          <img
            src="/logo.svg"
            alt="NS Logo"
            style={{ width: '30px', height: '30px', borderRadius: '8px', marginRight: '8px' }}
          />
          Nime<span>Stream</span>
        </Link>

        <nav className="nav-links nav-desktop">
          {navLinks.map(({ href, label }) => (
            <Link
              key={href}
              to={href}
              className={`nav-link ${pathname === href ? 'active' : ''}`}
            >
              {label}
            </Link>
          ))}
          <a
            href="https://kuroyomi.my.id"
            target="_blank"
            rel="noopener noreferrer"
            className="nav-link"
            style={{ color: 'var(--color-turquoise)' }}
          >
            Baca Komik ↗
          </a>
        </nav>

        <div style={{ display: 'flex', alignItems: 'center', gap: '0.5rem' }} className="search-desktop">
          <form onSubmit={handleSearch} style={{ display: 'flex', alignItems: 'center', gap: '0.4rem' }}>
            <sakuga-input
              ref={sakugaInputRef}
              placeholder="Cari anime..."
              value={query}
              style={{ width: '190px' }}
            ></sakuga-input>
          </form>
        </div>

        <div style={{ display: 'none', alignItems: 'center', gap: '0.5rem' }} className="mobile-controls-wrap">
          <button
            className="hamburger-btn"
            onClick={() => setMenuOpen((o) => !o)}
            aria-label="Toggle menu"
            style={{ display: 'flex' }}
          >
            {menuOpen ? (
              <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5">
                <path d="M18 6 6 18M6 6l12 12" />
              </svg>
            ) : (
              <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5">
                <path d="M4 6h16M4 12h16M4 18h16" />
              </svg>
            )}
          </button>
        </div>
      </div>

      {menuOpen && (
        <div className="mobile-menu">
          <form onSubmit={handleSearch} className="mobile-search">
            <svg fill="none" stroke="currentColor" strokeWidth="2" viewBox="0 0 24 24" width="16" height="16">
              <path strokeLinecap="round" strokeLinejoin="round" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
            </svg>
            <input
              type="text"
              placeholder="Cari anime..."
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </form>

          <nav className="mobile-nav">
            {navLinks.map(({ href, label }) => (
              <Link
                key={href}
                to={href}
                className={`mobile-nav-link ${pathname === href ? 'active' : ''}`}
                onClick={handleNavClick}
              >
                {label}
              </Link>
            ))}
            <a
              href="https://kuroyomi.my.id"
              target="_blank"
              rel="noopener noreferrer"
              className="mobile-nav-link"
              style={{ color: 'var(--color-turquoise)' }}
              onClick={handleNavClick}
            >
              📖 Baca Komik / Manga / Manhwa ↗
            </a>
          </nav>
        </div>
      )}
    </header>
  );
}
