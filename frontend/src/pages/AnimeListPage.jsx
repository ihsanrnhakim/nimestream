import { useState, useEffect } from 'react';
import { Link } from 'react-router-dom';

export default function AnimeListPage() {
  const [list, setList] = useState({});
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    fetch('/api/animelist')
      .then((r) => (r.ok ? r.json() : {}))
      .then((data) => {
        setList(data || {});
        setLoading(false);
      })
      .catch(() => setLoading(false));
  }, []);

  const letters = Object.keys(list).sort();

  return (
    <main>
      <div className="section-wrapper">
        <h1 className="section-title">Daftar Anime (A - Z)</h1>
        {loading ? (
          <p style={{ color: 'var(--text-muted)' }}>Memuat daftar anime...</p>
        ) : (
          <>
            <div style={{ display: 'flex', flexWrap: 'wrap', gap: '0.4rem', marginBottom: '1.5rem' }}>
              {letters.map((l) => (
                <a key={l} href={`#letter-${l}`} className="btn-mirror" style={{ padding: '0.3rem 0.6rem' }}>
                  {l}
                </a>
              ))}
            </div>
            {letters.map((letter) => (
              <div key={letter} id={`letter-${letter}`} style={{ marginBottom: '2rem' }}>
                <h2
                  style={{
                    color: 'var(--color-turquoise)',
                    borderBottom: '2px solid #000',
                    paddingBottom: '0.3rem',
                    marginBottom: '0.75rem',
                  }}
                >
                  {letter}
                </h2>
                <div
                  style={{
                    display: 'grid',
                    gridTemplateColumns: 'repeat(auto-fill, minmax(220px, 1fr))',
                    gap: '0.5rem',
                  }}
                >
                  {(list[letter] || []).map((item, idx) => (
                    <Link
                      key={item.slug || idx}
                      to={item.source === 'Kusonime' ? `/batch/kuso/${item.slug.replace(/^kuso-/, '')}` : `/anime/${item.slug}`}
                      className="btn-download"
                      style={{
                        display: 'block',
                        overflow: 'hidden',
                        textOverflow: 'ellipsis',
                        whiteSpace: 'nowrap',
                        padding: '0.45rem 0.7rem',
                      }}
                      title={item.title}
                    >
                      {item.title}
                    </Link>
                  ))}
                </div>
              </div>
            ))}
          </>
        )}
      </div>
    </main>
  );
}
