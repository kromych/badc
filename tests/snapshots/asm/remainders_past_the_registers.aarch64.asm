
remainders_past_the_registers.aarch64:	file format elf64-littleaarch64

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

<f>:
               	mov	x2, #0x0                // =0
               	mov	x1, #0x5                // =5
               	mov	x4, #0x4                // =4
               	mov	x15, #0xcccd            // =52429
               	movk	x15, #0xcccc, lsl #16
               	movk	x15, #0xcccc, lsl #32
               	movk	x15, #0xcccc, lsl #48
               	mov	x3, #0x6                // =6
               	mov	x12, #0x1f              // =31
               	mov	x5, #0x5556             // =21846
               	movk	x5, #0x5555, lsl #16
               	movk	x5, #0x5555, lsl #32
               	movk	x5, #0x5555, lsl #48
               	adrp	x9, <page>
               	and	x13, x0, #0x7
               	lsr	x6, x0, #1
               	umulh	x5, x6, x5
               	msub	x10, x5, x3, x0
               	b	<addr>
               	mov	x1, x4
               	mov	x4, x11
               	cmp	x4, x0
               	b.hs	<addr>
               	add	x11, x4, #0x1
               	mov	x6, #0x1                // =1
               	mov	x3, #0x0                // =0
               	mov	x1, x3
               	cmp	x1, x0
               	b.hs	<addr>
               	cmp	x4, #0x0
               	mov	x16, #0x1               // =1
               	csel	x2, x16, x2, ne
               	add	x1, x1, #0x1
               	cmp	x1, x0
               	b.lo	<addr>
               	add	x2, x2, x13
               	cmp	x6, x0
               	b.hs	<addr>
               	add	x1, x6, #0x1
               	str	x6, [x9, #0x20]
               	mov	x6, x1
               	b	<addr>
               	mov	x1, #0x1                // =1
               	sxtw	x6, w11
               	umulh	x5, x2, x15
               	lsr	x5, x5, #2
               	add	x5, x5, x5, lsl #2
               	sub	x7, x2, x5
               	add	x5, x2, #0x1
               	umulh	x8, x5, x15
               	lsr	x8, x8, #2
               	add	x8, x8, x8, lsl #2
               	sub	x8, x5, x8
               	cmp	w1, w10
               	b.hs	<addr>
               	add	x14, x1, #0x1
               	str	x1, [x9, #0x20]
               	mov	x1, x6
               	cbz	x1, <addr>
               	cmp	w7, #0x1
               	b.ne	<addr>
               	cbz	x8, <addr>
               	mov	x1, x3
               	mov	x1, x14
               	cmp	w1, w10
               	b.lo	<addr>
               	mov	x1, #0x0                // =0
               	cmp	w1, w10
               	b.hs	<addr>
               	add	x3, x1, #0x1
               	str	x1, [x9, #0x20]
               	cmp	x11, #0x1
               	b.eq	<addr>
               	mul	x2, x2, x12
               	mov	x1, x3
               	cmp	w1, w10
               	b.lo	<addr>
               	b	<addr>
               	add	x0, x2, x1
               	ret

<main>:
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	mov	x0, #0x7                // =7
               	bl	<addr>
               	mov	x20, x0
               	cmp	x20, #0xfe
               	b.eq	<addr>
               	mov	x1, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cmp	x20, #0xfe
               	cset	x0, ne
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
