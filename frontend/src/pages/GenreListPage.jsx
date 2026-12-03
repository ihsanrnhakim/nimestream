import { useState, useEffect } from 'react';
import { Link } from 'react-router-dom';

export default function GenreListPage() {
  const [genres, setGenres] = useState([]);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    fetch('/api/genres')
      .then((r) => (r.ok ? r.json() : []))
      .then((data) => {
        setGenres(Array.isArray(data) ? data : []);
        setLoading(false);
      })
      .catch(() => setLoading(false));
  }, []);

  return (
    <main>
      <div className="section-wrapper">
        <h1 className="section-title">Genre Anime</h1>
        {loading ? (
          <p style={{ color: 'var(--text-muted)' }}>Memuat genre...</p>
        ) : (
          <div style={{ display: 'flex', flexWrap: 'wrap', gap: '0.6rem' }}>
            {genres.map((g, idx) => (
              <Link
                key={g.slug || idx}
                to={`/genres/${g.slug}`}
                className="btn-mirror"
                style={{ padding: '0.55rem 1rem', fontWeight: 700 }}
              >
                {g.title}
              </Link>
            ))}
          </div>
        )}
      </div>
    </main>
  );
}
