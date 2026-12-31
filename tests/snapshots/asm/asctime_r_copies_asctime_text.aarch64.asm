
asctime_r_copies_asctime_text.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x60
               	add	x0, sp, #0x28
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	stp	xzr, xzr, [x0, #0x20]
               	str	xzr, [x0, #0x30]
               	mov	x1, #0x46               // =70
               	str	w1, [sp, #0x3c]
               	mov	x1, #0xd                // =13
               	movk	x1, #0xf, lsl #32
               	mov	x2, #0x4                // =4
               	movk	x2, #0xe, lsl #32
               	str	x2, [sp, #0x40]
               	str	x1, [sp, #0x30]
               	mov	x1, #0x5                // =5
               	movk	x1, #0x4, lsl #32
               	str	x1, [sp, #0x28]
               	adrp	x1, <page>
               	ldr	x1, [x1, <lo12>]
               	blr	x1
               	cbz	x0, <addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x7878787878787878 // =8680820740569200760
               	str	x0, [sp, #0x8]
               	str	x0, [sp, #0x10]
               	str	x0, [sp, #0x18]
               	mov	x0, #0x7878             // =30840
               	strh	w0, [sp, #0x20]
               	add	x0, sp, #0x28
               	add	x1, sp, #0x8
               	bl	<addr>
               	mov	x1, x0
               	add	x0, sp, #0x8
               	cmp	x1, x0
               	b.ne	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xb                // =11
               	str	w0, [sp, #0x38]
               	mov	x0, #0x1f               // =31
               	str	w0, [sp, #0x34]
               	add	x0, sp, #0x28
               	add	x1, sp, #0x8
               	bl	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
