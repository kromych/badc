
wide_local_reread_after_byte_store.aarch64:	file format elf64-littleaarch64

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

<keep>:
               	adrp	x1, <page>
               	str	x0, [x1, #0x50]
               	ret

<long_double_reread>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0]
               	str	x1, [sp]
               	ldr	x0, [x0, #0x8]
               	str	x0, [sp, #0x8]
               	mov	x0, sp
               	bl	<addr>
               	add	x7, sp, #0x10
               	ldr	x0, [sp]
               	str	x0, [sp, #0x10]
               	ldr	x0, [sp, #0x8]
               	str	x0, [sp, #0x18]
               	ldrb	w1, [sp, #0xf]
               	eor	x1, x1, #0x1
               	strb	w1, [sp, #0xf]
               	add	x1, sp, #0x20
               	ldr	x2, [sp]
               	str	x2, [sp, #0x20]
               	ldr	x2, [sp, #0x8]
               	str	x2, [sp, #0x28]
               	ldr	x2, [sp, #0x10]
               	stp	x2, x0, [sp, #0x30]
               	ldrb	w0, [sp, #0x3f]
               	eor	x0, x0, #0x1
               	strb	w0, [sp, #0x3f]
               	ldr	q0, [x1]
               	ldr	q1, [x7]
               	bl	<addr>
               	cbz	w0, <addr>
               	add	x7, sp, #0x20
               	add	x0, sp, #0x30
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	b	<addr>

<vector_reread>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	adrp	x0, <page>
               	ldrb	w0, [x0, #0x30]
               	dup	v0.16b, w0
               	str	q0, [sp]
               	mov	x0, sp
               	bl	<addr>
               	ldr	q0, [sp]
               	mov	x0, #0x60               // =96
               	strb	w0, [sp, #0x9]
               	ldr	q1, [sp]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	shl	v0.16b, v0.16b, #0x1
               	eor	v0.16b, v0.16b, v1.16b
               	str	q0, [x0]
               	umov	w0, v0.b[9]
               	cmp	w0, #0x62
               	b.ne	<addr>
               	umov	w0, v0.b[3]
               	cmp	w0, #0x3
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2                // =2
               	b	<addr>

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	bl	<addr>
               	b	<addr>
