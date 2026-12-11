export function ErrorAlert({ pesan, onCobaLagi }: { pesan: string; onCobaLagi?: () => void }) {
  return (
    <div className="error" role="alert">
      <span>{pesan}</span>
      {onCobaLagi && (
        <button type="button" onClick={onCobaLagi}>
          Coba lagi
        </button>
      )}
    </div>
  );
}
