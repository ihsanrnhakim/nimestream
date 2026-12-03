import { useState } from 'react';

export default function SynopsisBox({ htmlContent }) {
  const [isExpanded, setIsExpanded] = useState(false);

  if (!htmlContent) return null;

  return (
    <div className="synopsis-wrapper">
      <div
        className={`synopsis-content ${isExpanded ? 'expanded' : 'collapsed'}`}
        dangerouslySetInnerHTML={{ __html: htmlContent }}
      />
      <button onClick={() => setIsExpanded(!isExpanded)} className="synopsis-toggle-btn">
        {isExpanded ? 'Sembunyikan ▲' : 'Baca Selengkapnya ▼'}
      </button>
    </div>
  );
}
