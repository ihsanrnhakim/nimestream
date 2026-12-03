import { useState, useEffect } from 'react';
import { Link, useParams, useSearchParams } from 'react-router-dom';
import AnimeGrid from '../components/AnimeGrid';

function PaginatedGridPage({ title, apiUrl, basePath, isBatch = false }) {
  const [searchParams] = useSearchParams();
  const page = searchParams.get('page') || '1';
  const [data, setData] = useState({ items: [], pagination: [] });
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    setLoading(true);
    const sep = apiUrl.includes('?') ? '&' : '?';
    fetch(`${apiUrl}${sep}page=${page}`)
      .then((r) => (r.ok ? r.json() : { items: [], pagination: [] }))
      .then((json) => {
        setData({ items: json.items || [], pagination: json.pagination || [] });
        setLoading(false);
      })
      .catch(() => setLoading(false));
  }, [apiUrl, page]);

  return (
    <main>
      <div className="section-wrapper">
        <h1 className="section-title">{title}</h1>
        {loading ? (
          <p style={{ color: 'var(--text-muted)', padding: '2rem 0' }}>Memuat data...</p>
        ) : data.items.length === 0 ? (
          <p style={{ color: 'var(--text-muted)', padding: '2rem 0' }}>Tidak ada anime ditemukan.</p>
        ) : (
          <AnimeGrid title="" items={data.items} isBatch={isBatch} />
        )}

        {data.pagination.length > 0 && (
          <div className="pagination" style={{ display: 'flex', gap: '0.5rem', flexWrap: 'wrap', marginTop: '1.5rem' }}>
            {data.pagination.map((p, idx) =>
              p.page ? (
                <Link
                  key={idx}
                  to={`${basePath}?page=${p.page}`}
                  className={`btn-mirror ${p.active ? 'active' : ''}`}
                >
                  {p.text}
                </Link>
              ) : (
                <span key={idx} className={`btn-mirror ${p.active ? 'active' : ''}`} style={{ opacity: p.active ? 1 : 0.5 }}>
                  {p.text}
                </span>
              )
            )}
          </div>
        )}
      </div>
    </main>
  );
}

export function OngoingPage() {
  return <PaginatedGridPage title="Anime On-Going" apiUrl="/api/ongoing-list" basePath="/ongoing-anime" />;
}

export function CompletePage() {
  return <PaginatedGridPage title="Anime Tamat (Completed)" apiUrl="/api/complete-anime" basePath="/complete-anime" />;
}

export function BatchListPage() {
  return <PaginatedGridPage title="Download Batch Anime (Kusonime)" apiUrl="/api/kusonime/latest" basePath="/batch-list" isBatch />;
}

export function GenreDetailPage() {
  const { slug } = useParams();
  return (
    <PaginatedGridPage
      title={`Genre: ${(slug || '').replace(/-/g, ' ').toUpperCase()}`}
      apiUrl={`/api/genres/${slug}`}
      basePath={`/genres/${slug}`}
    />
  );
}
