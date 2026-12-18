/** Linux only: password login signs out LINE for Windows on the same account. */
export function PasswordWarning() {
  return (
    <p className="max-w-64 text-center text-[11px] leading-relaxed text-secondary">
      การเข้าสู่ระบบด้วยรหัสผ่านจะทำให้ LINE บน Windows PC ออกจากระบบ ใช้ QR code ถ้าต้องการใช้ทั้งสองเครื่อง
    </p>
  );
}
