
pthread_cond_timedwait.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xc0
               	add	x0, sp, #0x80
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x80
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x80
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x20
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	add	x0, sp, #0x50
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	add	x0, sp, #0x20
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	str	x0, [sp, #0x10]
               	str	xzr, [sp, #0x18]
               	add	x0, sp, #0x50
               	add	x1, sp, #0x20
               	add	x2, sp, #0x10
               	bl	<addr>
               	str	x0, [sp, #0x8]
               	add	x0, sp, #0x20
               	bl	<addr>
               	add	x0, sp, #0x50
               	bl	<addr>
               	add	x0, sp, #0x20
               	bl	<addr>
               	ldr	x16, [sp, #0x8]
               	cmp	w16, #0x0
               	mov	x17, #0x4               // =4
               	csel	x0, xzr, x17, ne
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
