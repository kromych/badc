
termios_ioctl_requests.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	add	x0, sp, #0x8
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x30               // =48
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	wzr, [sp, #0x10]
               	mov	x0, #0x18               // =24
               	movk	x0, #0x50, lsl #16
               	str	x0, [sp, #0x18]
               	ldrsw	x0, [sp, #0x8]
               	mov	x1, #0x5415             // =21525
               	add	x2, sp, #0x10
               	bl	<addr>
               	sxtw	x0, w0
               	cmn	x0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x31               // =49
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x8]
               	mov	x1, #0x5414             // =21524
               	add	x2, sp, #0x18
               	bl	<addr>
               	sxtw	x0, w0
               	cmn	x0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x32               // =50
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x8]
               	bl	<addr>
               	ldrsw	x0, [sp, #0xc]
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
