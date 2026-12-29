
records_of_doubles_across_loops.aarch64:	file format elf64-littleaarch64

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

<orbit>:
               	fmov	d4, d0
               	ldp	d0, d1, [x1]
               	ldp	d2, d3, [x1, #0x10]
               	mov	x1, #0x0                // =0
               	fmov	d6, #1.00000000
               	cmp	w1, w0
               	b.ge	<addr>
               	fmul	d5, d1, d1
               	fmadd	d5, d0, d0, d5
               	fdiv	d5, d6, d5
               	fneg	d7, d0
               	fmul	d7, d7, d5
               	fneg	d19, d1
               	fmul	d5, d19, d5
               	fmadd	d0, d4, d2, d0
               	fmadd	d1, d4, d3, d1
               	fmadd	d2, d4, d7, d2
               	fmadd	d3, d4, d5, d3
               	add	x1, x1, #0x1
               	cmp	w1, w0
               	b.lt	<addr>
               	ret

<digest>:
               	ldr	d1, [x1]
               	fmov	x0, d1
               	ldp	d2, d4, [x1, #0x8]
               	ldr	d5, [x1, #0x18]
               	lsr	x0, x0, #40
               	fmov	d3, #1.00000000
               	fmul	d6, d2, d2
               	fmadd	d6, d1, d1, d6
               	fdiv	d6, d3, d6
               	fneg	d7, d1
               	fmul	d7, d7, d6
               	fneg	d19, d2
               	fmul	d6, d19, d6
               	fmadd	d1, d0, d4, d1
               	fmadd	d2, d0, d5, d2
               	fmadd	d4, d0, d7, d4
               	fmadd	d5, d0, d6, d5
               	fmov	x1, d1
               	mov	x2, #0x1f               // =31
               	lsr	x1, x1, #40
               	madd	x0, x0, x2, x1
               	fmul	d6, d2, d2
               	fmadd	d6, d1, d1, d6
               	fdiv	d6, d3, d6
               	fneg	d7, d1
               	fmul	d7, d7, d6
               	fneg	d19, d2
               	fmul	d6, d19, d6
               	fmadd	d1, d0, d4, d1
               	fmadd	d2, d0, d5, d2
               	fmadd	d4, d0, d7, d4
               	fmadd	d5, d0, d6, d5
               	fmov	x1, d1
               	mov	x2, #0x1f               // =31
               	lsr	x1, x1, #40
               	madd	x0, x0, x2, x1
               	fmul	d6, d2, d2
               	fmadd	d6, d1, d1, d6
               	fdiv	d3, d3, d6
               	fneg	d6, d1
               	fmul	d6, d6, d3
               	fneg	d7, d2
               	fmul	d3, d7, d3
               	fmadd	d1, d0, d4, d1
               	fmadd	d2, d0, d5, d2
               	fmadd	d4, d0, d6, d4
               	fmadd	d0, d0, d3, d5
               	fmov	x1, d1
               	fmov	x2, d2
               	fmov	x3, d4
               	fmov	x4, d0
               	eor	x0, x0, x1
               	eor	x0, x0, x2
               	eor	x0, x0, x3
               	eor	x0, x0, x4
               	ret

<joined>:
               	fmov	d1, #2.00000000
               	movi	d2, #0000000000000000
               	fmul	d2, d0, d2
               	fadd	d2, d1, d2
               	fmov	d3, #1.00000000
               	fadd	d2, d2, d3
               	fmul	d0, d0, d1
               	fadd	d0, d2, d0
               	ret

<generated>:
               	adrp	x16, <addr>
               	ldr	d0, [x16, #0x78]
               	ret

<keeps>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	mov	x1, sp
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x2, x3, [x0]
               	ldp	x4, x5, [x0, #0x10]
               	stp	x2, x3, [sp]
               	stp	x4, x5, [sp, #0x10]
               	mov	x16, x1
               	mov	x1, x0
               	mov	x0, x16
               	mov	x2, #0x20               // =32
               	bl	<addr>
               	sxtw	x0, w0
               	mov	x1, #0x0                // =0
               	cbnz	x0, <addr>
               	ldr	d0, [sp, #0x8]
               	fmov	x0, d0
               	lsr	x0, x0, #63
               	cmp	w0, #0x0
               	cset	x0, ne
               	cbz	x0, <addr>
               	ldr	d0, [sp, #0x10]
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x1, hi
               	mov	x0, x1
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, x1
               	b	<addr>

<main>:
               	stp	x20, x21, [sp, #-0x80]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x29, x30, [sp, #0x70]
               	add	x29, sp, #0x70
               	add	x1, sp, #0x30
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	adrp	x16, <addr>
               	ldr	d0, [x16, #0x80]
               	mov	x0, #0x3e8              // =1000
               	bl	<addr>
               	adrp	x16, <addr>
               	ldr	d2, [x16, #0x88]
               	fsub	d2, d0, d2
               	fabs	d3, d2
               	adrp	x16, <addr>
               	ldr	d2, [x16, #0x90]
               	fcmpe	d3, d2
               	mov	x20, #0x0               // =0
               	b.pl	<addr>
               	adrp	x16, <addr>
               	ldr	d3, [x16, #0x98]
               	fsub	d3, d1, d3
               	fabs	d3, d3
               	fcmpe	d3, d2
               	cset	x20, mi
               	cbnz	w20, <addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	fmov	d0, #0.25000000
               	mov	x0, #0x3                // =3
               	add	x1, sp, #0x30
               	bl	<addr>
               	fmov	x21, d0
               	fmov	x22, d1
               	fmov	x23, d2
               	fmov	x24, d3
               	fmov	d0, #0.25000000
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x30
               	bl	<addr>
               	fmov	x0, d0
               	lsr	x25, x0, #40
               	fmov	d0, #0.25000000
               	mov	x0, #0x1                // =1
               	add	x1, sp, #0x30
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	fmov	x1, d0
               	lsr	x1, x1, #40
               	madd	x25, x25, x0, x1
               	fmov	d0, #0.25000000
               	mov	x0, #0x2                // =2
               	add	x1, sp, #0x30
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	fmov	x1, d0
               	lsr	x1, x1, #40
               	madd	x0, x25, x0, x1
               	eor	x0, x0, x21
               	eor	x0, x0, x22
               	eor	x0, x0, x23
               	eor	x21, x0, x24
               	fmov	d0, #0.25000000
               	mov	x0, #0x3                // =3
               	add	x1, sp, #0x30
               	bl	<addr>
               	cmp	x0, x21
               	b.eq	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x20, #0x0               // =0
               	fmov	d0, #0.50000000
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x3                // =3
               	bl	<addr>
               	fmov	d1, #4.00000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	fmov	d0, #0.50000000
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x3                // =3
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x20, #0x0               // =0
               	mov	x0, #0x2a               // =42
               	mov	x1, #0x5                // =5
               	bl	<addr>
               	fmov	d1, #1.00000000
               	fcmpe	d0, d1
               	b.lt	<addr>
               	fmov	d1, #2.00000000
               	fcmpe	d0, d1
               	b.mi	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x20, #0x0               // =0
               	mov	x16, #0x1               // =1
               	fmov	d0, x16
               	fmov	d1, #1.00000000
               	str	d1, [sp, #0x50]
               	mov	x16, #-0x8000000000000000 // =-9223372036854775808
               	fmov	d1, x16
               	str	d1, [sp, #0x58]
               	mov	x16, #0x7fc00000        // =2143289344
               	fmov	s1, w16
               	fcvt	d1, s1
               	stp	d1, d0, [sp, #0x60]
               	add	x0, sp, #0x50
               	mov	x1, #0x4                // =4
               	bl	<addr>
               	cbnz	w0, <addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x20, #0x0               // =0
               	cmp	w20, #0x0
               	cset	x0, eq
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
