import { useState, useEffect } from 'react';
import { useSearchParams, useNavigate } from 'react-router-dom';
import AnimeGrid from '../components/AnimeGrid';

export default function SearchPage() {
  const [searchParams] = useSearchParams();
  const q = searchParams.get('q') || '';
  const navigate = useNavigate();
  const [results, setResults] = useState([]);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!q.trim()) {
      setResults([]);
      return;
    }
    setLoading(true);
    fetch(`/api/search?q=${encodeURIComponent(q)}`)
      .then((r) => (r.ok ? r.json() : []))
      .then((data) => {
        if (Array.isArray(data) && data.length === 1 && data[0].redirect && data[0].slug) {
          navigate(`/anime/${data[0].slug}`, { replace: true });
          return;
        }
        setResults(Array.isArray(data) ? data : []);
        setLoading(false);
      })
      .catch(() => setLoading(false));
  }, [q, navigate]);

  return (
    <main>
      <div className="section-wrapper">
        <h1 className="section-title">
          Hasil Pencarian: <span style={{ color: 'var(--color-turquoise)' }}>{q || '...'}</span>
        </h1>
        {loading ? (
          <p style={{ color: 'var(--text-muted)' }}>Mencari anime di semua sumber...</p>
        ) : results.length === 0 ? (
          <p style={{ color: 'var(--text-muted)' }}>
            {q ? 'Tidak ada hasil yang cocok.' : 'Masukkan kata kunci pencarian di atas.'}
          </p>
        ) : (
          <AnimeGrid title="" items={results} />
        )}
      </div>
    </main>
  );
}
