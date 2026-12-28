
tailrec_bitwise_accumulates.aarch64:	file format elf64-littleaarch64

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

<load_le32>:
               	mov	x1, x0
               	mov	x0, #0x0                // =0
               	mov	x2, x0
               	ldrb	w3, [x1, x0]
               	lsl	x4, x0, #3
               	lsl	x3, x3, x4
               	add	x0, x0, #0x1
               	orr	x2, x2, x3
               	cmp	w0, #0x4
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	add	x0, sp, #0x8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	w16, [x1]
               	str	w16, [x0]
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	mov	x17, #0x5678            // =22136
               	movk	x17, #0x1234, lsl #16
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x5a5a             // =23130
               	movk	x1, #0x5a5a, lsl #16
               	mov	x0, #0x1                // =1
               	mov	x2, #0x79b9             // =31161
               	movk	x2, #0x9e37, lsl #16
               	mul	x3, x0, x2
               	eor	x1, x1, x3
               	add	x0, x0, #0x1
               	cmp	w0, #0x64
               	b.ls	<addr>
               	mov	x17, #0x6a3e            // =27198
               	movk	x17, #0x290b, lsl #16
               	cmp	w1, w17
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0xffff             // =65535
               	mov	x2, #0x1                // =1
               	mov	x0, x2
               	and	x3, x0, #0xf
               	lsl	x3, x2, x3
               	mvn	x3, x3
               	and	x3, x3, #0xffff
               	and	x1, x1, x3
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.ls	<addr>
               	cbz	w1, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
