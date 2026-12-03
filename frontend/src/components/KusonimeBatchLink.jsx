import { useState, useEffect } from 'react';

export default function KusonimeBatchLink({ animeTitle }) {
  const [batchDetails, setBatchDetails] = useState(null);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!animeTitle) return;

    const extractSeason = (titleStr) => {
      const t = titleStr.toLowerCase();
      const ordMatch = t.match(/(\d+)(?:st|nd|rd|th)\s+season/);
      if (ordMatch) return parseInt(ordMatch[1], 10);
      const seasonMatch = t.match(/season\s+(\d+)/);
      if (seasonMatch) return parseInt(seasonMatch[1], 10);
      const sMatch = t.match(/\bs(\d+)\b/);
      if (sMatch) return parseInt(sMatch[1], 10);
      return 1;
    };

    const targetSeason = extractSeason(animeTitle);
    const cleanTitle = animeTitle
      .replace(/subtitle indonesia/gi, '')
      .replace(/sub indo/gi, '')
      .replace(/season \d+/gi, '')
      .replace(/s\d+/gi, '')
      .trim();

    if (!cleanTitle) return;

    setLoading(true);
    fetch(`/api/kusonime/search?q=${encodeURIComponent(cleanTitle)}`)
      .then((res) => (res.ok ? res.json() : []))
      .then((data) => {
        if (data && data.length > 0) {
          const targetNorm = cleanTitle.toLowerCase().replace(/[^a-z0-9]/g, '');
          const match = data.find((item) => {
            const itemNorm = (item.title || '')
              .toLowerCase()
              .replace(/subtitle indonesia|sub indo|season \d+|s\d+/gi, '')
              .replace(/[^a-z0-9]/g, '');
            const isTitleMatch = itemNorm.includes(targetNorm) || targetNorm.includes(itemNorm);
            return isTitleMatch && targetSeason === extractSeason(item.title || '');
          });
          if (match) {
            return fetch(`/api/kusonime/detail/${match.slug}`);
          }
        }
        return null;
      })
      .then((res) => (res && res.ok ? res.json() : null))
      .then((details) => {
        setBatchDetails(details);
        setLoading(false);
      })
      .catch(() => setLoading(false));
  }, [animeTitle]);

  if (loading) {
    return (
      <p style={{ color: 'var(--text-muted)', fontSize: '0.85rem' }}>
        Mencari link batch download...
      </p>
    );
  }
  if (!batchDetails || !batchDetails.downloads || batchDetails.downloads.length === 0) {
    return null;
  }

  return (
    <div className="download-box" style={{ marginTop: '1.5rem' }}>
      <h3 className="section-title">📦 Download Batch (Kusonime)</h3>
      {batchDetails.downloads.map((group, idx) => (
        <div key={idx} style={{ marginBottom: '1rem' }}>
          <h4 style={{ fontSize: '0.9rem', color: 'var(--color-turquoise)', marginBottom: '0.5rem' }}>
            {group.title}
          </h4>
          {(group.links || []).map((row, rIdx) => (
            <div key={rIdx} className="download-row">
              <span className="download-quality">{row.quality}</span>
              <div className="download-links">
                {(row.servers || []).map((srv, sIdx) => (
                  <a
                    key={sIdx}
                    href={srv.url}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="btn-download"
                  >
                    {srv.server}
                  </a>
                ))}
              </div>
            </div>
          ))}
        </div>
      ))}
    </div>
  );
}
