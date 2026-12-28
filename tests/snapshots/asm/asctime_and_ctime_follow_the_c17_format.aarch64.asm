
asctime_and_ctime_follow_the_c17_format.aarch64:	file format elf64-littleaarch64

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
               	stp	x20, x21, [sp, #-0xb0]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0xa0]
               	add	x29, sp, #0xa0
               	mov	x20, #0x1               // =1
               	add	x21, sp, #0x48
               	add	x22, sp, #0x68
               	stp	xzr, xzr, [x22]
               	stp	xzr, xzr, [x22, #0x10]
               	stp	xzr, xzr, [x22, #0x20]
               	str	xzr, [x22, #0x30]
               	mov	x0, #0xd                // =13
               	movk	x0, #0x2a, lsl #32
               	str	x0, [sp, #0x68]
               	mov	x0, #0x3                // =3
               	stp	w0, w20, [sp, #0x70]
               	mov	x0, #0xb                // =11
               	str	w0, [sp, #0x7c]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x0, x20, x17
               	lsr	x0, x0, #32
               	mov	x1, #0x7                // =7
               	msub	x0, x0, x1, x20
               	str	w0, [sp, #0x80]
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	add	x3, x1, x0, lsl #2
               	mov	x4, x20
               	add	x0, sp, #0x28
               	mov	x1, #0x20               // =32
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	bl	<addr>
               	mov	x0, x22
               	bl	<addr>
               	add	x1, sp, #0x28
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, x22
               	mov	x1, x21
               	bl	<addr>
               	cmp	x0, x21
               	b.ne	<addr>
               	mov	x0, x21
               	add	x1, sp, #0x28
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x1f
               	b.le	<addr>
               	mov	x0, #0x4515             // =17685
               	movk	x0, #0x4e64, lsl #16
               	str	x0, [sp, #0x60]
               	add	x0, sp, #0x60
               	bl	<addr>
               	bl	<addr>
               	mov	x1, x0
               	add	x0, sp, #0x80
               	bl	<addr>
               	add	x0, sp, #0x60
               	bl	<addr>
               	add	x1, sp, #0x80
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x21               // =33
               	ldp	x29, x30, [sp, #0xa0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xb0
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0xa0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xb0
               	ret
               	mov	x0, #0x20               // =32
               	ldp	x29, x30, [sp, #0xa0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xb0
               	ret
               	mov	x0, x20
               	ldp	x29, x30, [sp, #0xa0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xb0
               	ret
