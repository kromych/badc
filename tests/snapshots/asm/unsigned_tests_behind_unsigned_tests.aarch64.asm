
unsigned_tests_behind_unsigned_tests.aarch64:	file format elf64-littleaarch64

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

<at_least_4>:
               	cmp	x0, #0x4
               	b.lo	<addr>
               	add	x3, x0, #0x1
               	cmn	x0, #0x1
               	cset	x2, eq
               	lsl	x4, x2, #4
               	orr	x4, x4, #0xe
               	cmp	x3, x0
               	cset	x3, hi
               	orr	x3, x4, x3, lsl #5
               	orr	x3, x3, #0x40
               	sub	x4, x0, #0x4
               	cmp	x4, #0xa
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #7
               	add	x4, x0, #0x3
               	cmp	x4, #0x7
               	cset	x4, eq
               	orr	x3, x3, x4, lsl #8
               	cmp	x0, x1
               	cset	x4, ls
               	orr	x3, x3, x4, lsl #9
               	cmp	x0, x1
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #10
               	cmp	x1, #0x0
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #11
               	sub	x4, x1, #0x1
               	cmp	x4, x1
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #12
               	orr	x2, x3, x2, lsl #13
               	cmp	x0, #0x0
               	cset	x3, lt
               	orr	x2, x2, x3, lsl #14
               	lsr	x0, x0, #63
               	orr	x0, x2, x0, lsl #15
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	ret
               	cmp	w0, #0x0
               	cset	x2, eq
               	cmp	w0, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #1
               	add	x3, x0, #0x1
               	cmp	w3, w0
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #5
               	sub	x3, x0, #0x1
               	cmp	x3, #0x3
               	cset	x3, hs
               	orr	x2, x2, x3, lsl #6
               	cmp	x0, x1
               	cset	x3, ls
               	orr	x2, x2, x3, lsl #9
               	cmp	x0, x1
               	cset	x0, ne
               	orr	x0, x2, x0, lsl #10
               	cmp	x1, #0x0
               	cset	x2, ne
               	orr	x0, x0, x2, lsl #11
               	sub	x2, x1, #0x1
               	cmp	x2, x1
               	cset	x2, lo
               	orr	x0, x0, x2, lsl #12
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	orr	x0, x0, #0x10000000000
               	ret

<at_least_4_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	ldr	x1, [sp]
               	cmp	x1, #0x0
               	cset	x1, eq
               	ldr	x2, [sp]
               	cmp	x2, #0x0
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #1
               	ldr	x2, [sp]
               	cmp	x2, #0x3
               	cset	x2, hi
               	orr	x1, x1, x2, lsl #2
               	ldr	x2, [sp]
               	cmp	x2, #0x4
               	cset	x2, hs
               	orr	x1, x1, x2, lsl #3
               	ldr	x2, [sp]
               	add	x2, x2, #0x1
               	ldr	x3, [sp]
               	cmp	x2, x3
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #4
               	ldr	x2, [sp]
               	add	x2, x2, #0x1
               	ldr	x3, [sp]
               	cmp	x2, x3
               	cset	x2, hi
               	orr	x1, x1, x2, lsl #5
               	ldr	x2, [sp]
               	sub	x2, x2, #0x1
               	cmp	x2, #0x3
               	cset	x2, hs
               	orr	x1, x1, x2, lsl #6
               	ldr	x2, [sp]
               	sub	x2, x2, #0x4
               	cmp	x2, #0xa
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #7
               	ldr	x2, [sp]
               	add	x2, x2, #0x3
               	cmp	x2, #0x7
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #8
               	ldr	x2, [sp]
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, ls
               	orr	x1, x1, x2, lsl #9
               	ldr	x2, [sp]
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #10
               	ldr	x2, [sp, #0x8]
               	cmp	x2, #0x0
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #11
               	ldr	x2, [sp, #0x8]
               	sub	x2, x2, #0x1
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #12
               	ldr	x2, [sp]
               	cmn	x2, #0x1
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #13
               	ldr	x2, [sp]
               	cmp	x2, #0x0
               	cset	x2, lt
               	orr	x1, x1, x2, lsl #14
               	ldr	x2, [sp]
               	lsr	x2, x2, #63
               	orr	x1, x1, x2, lsl #15
               	ldr	x2, [sp, #0x8]
               	add	x2, x2, #0x1
               	cmp	x2, #0x0
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #16
               	orr	x2, x1, #0x10000000000
               	cmp	x0, #0x4
               	csel	x0, x1, x2, hs
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_3>:
               	cmp	x0, #0x3
               	b.ls	<addr>
               	add	x3, x0, #0x1
               	cmn	x0, #0x1
               	cset	x2, eq
               	lsl	x4, x2, #4
               	orr	x4, x4, #0xe
               	cmp	x3, x0
               	cset	x3, hi
               	orr	x3, x4, x3, lsl #5
               	orr	x3, x3, #0x40
               	sub	x4, x0, #0x4
               	cmp	x4, #0xa
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #7
               	add	x4, x0, #0x3
               	cmp	x4, #0x7
               	cset	x4, eq
               	orr	x3, x3, x4, lsl #8
               	cmp	x0, x1
               	cset	x4, ls
               	orr	x3, x3, x4, lsl #9
               	cmp	x0, x1
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #10
               	cmp	x1, #0x0
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #11
               	sub	x4, x1, #0x1
               	cmp	x4, x1
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #12
               	orr	x2, x3, x2, lsl #13
               	cmp	x0, #0x0
               	cset	x3, lt
               	orr	x2, x2, x3, lsl #14
               	lsr	x0, x0, #63
               	orr	x0, x2, x0, lsl #15
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	ret
               	cmp	w0, #0x0
               	cset	x2, eq
               	cmp	w0, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #1
               	add	x3, x0, #0x1
               	cmp	w3, w0
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #5
               	sub	x3, x0, #0x1
               	cmp	x3, #0x3
               	cset	x3, hs
               	orr	x2, x2, x3, lsl #6
               	cmp	x0, x1
               	cset	x3, ls
               	orr	x2, x2, x3, lsl #9
               	cmp	x0, x1
               	cset	x0, ne
               	orr	x0, x2, x0, lsl #10
               	cmp	x1, #0x0
               	cset	x2, ne
               	orr	x0, x0, x2, lsl #11
               	sub	x2, x1, #0x1
               	cmp	x2, x1
               	cset	x2, lo
               	orr	x0, x0, x2, lsl #12
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	orr	x0, x0, #0x10000000000
               	ret

<above_3_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	ldr	x1, [sp]
               	cmp	x1, #0x0
               	cset	x1, eq
               	ldr	x2, [sp]
               	cmp	x2, #0x0
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #1
               	ldr	x2, [sp]
               	cmp	x2, #0x3
               	cset	x2, hi
               	orr	x1, x1, x2, lsl #2
               	ldr	x2, [sp]
               	cmp	x2, #0x4
               	cset	x2, hs
               	orr	x1, x1, x2, lsl #3
               	ldr	x2, [sp]
               	add	x2, x2, #0x1
               	ldr	x3, [sp]
               	cmp	x2, x3
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #4
               	ldr	x2, [sp]
               	add	x2, x2, #0x1
               	ldr	x3, [sp]
               	cmp	x2, x3
               	cset	x2, hi
               	orr	x1, x1, x2, lsl #5
               	ldr	x2, [sp]
               	sub	x2, x2, #0x1
               	cmp	x2, #0x3
               	cset	x2, hs
               	orr	x1, x1, x2, lsl #6
               	ldr	x2, [sp]
               	sub	x2, x2, #0x4
               	cmp	x2, #0xa
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #7
               	ldr	x2, [sp]
               	add	x2, x2, #0x3
               	cmp	x2, #0x7
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #8
               	ldr	x2, [sp]
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, ls
               	orr	x1, x1, x2, lsl #9
               	ldr	x2, [sp]
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #10
               	ldr	x2, [sp, #0x8]
               	cmp	x2, #0x0
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #11
               	ldr	x2, [sp, #0x8]
               	sub	x2, x2, #0x1
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #12
               	ldr	x2, [sp]
               	cmn	x2, #0x1
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #13
               	ldr	x2, [sp]
               	cmp	x2, #0x0
               	cset	x2, lt
               	orr	x1, x1, x2, lsl #14
               	ldr	x2, [sp]
               	lsr	x2, x2, #63
               	orr	x1, x1, x2, lsl #15
               	ldr	x2, [sp, #0x8]
               	add	x2, x2, #0x1
               	cmp	x2, #0x0
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #16
               	orr	x2, x1, #0x10000000000
               	cmp	x0, #0x3
               	csel	x0, x1, x2, hi
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<below_4>:
               	cmp	x0, #0x4
               	b.hs	<addr>
               	cmp	w0, #0x0
               	cset	x2, eq
               	cmp	w0, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #1
               	add	x3, x0, #0x1
               	cmp	w3, w0
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #5
               	sub	x3, x0, #0x1
               	cmp	x3, #0x3
               	cset	x3, hs
               	orr	x2, x2, x3, lsl #6
               	cmp	x0, x1
               	cset	x3, ls
               	orr	x2, x2, x3, lsl #9
               	cmp	x0, x1
               	cset	x0, ne
               	orr	x0, x2, x0, lsl #10
               	cmp	x1, #0x0
               	cset	x2, ne
               	orr	x0, x0, x2, lsl #11
               	sub	x2, x1, #0x1
               	cmp	x2, x1
               	cset	x2, lo
               	orr	x0, x0, x2, lsl #12
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	ret
               	add	x3, x0, #0x1
               	cmn	x0, #0x1
               	cset	x2, eq
               	lsl	x4, x2, #4
               	orr	x4, x4, #0xe
               	cmp	x3, x0
               	cset	x3, hi
               	orr	x3, x4, x3, lsl #5
               	orr	x3, x3, #0x40
               	sub	x4, x0, #0x4
               	cmp	x4, #0xa
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #7
               	add	x4, x0, #0x3
               	cmp	x4, #0x7
               	cset	x4, eq
               	orr	x3, x3, x4, lsl #8
               	cmp	x0, x1
               	cset	x4, ls
               	orr	x3, x3, x4, lsl #9
               	cmp	x0, x1
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #10
               	cmp	x1, #0x0
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #11
               	sub	x4, x1, #0x1
               	cmp	x4, x1
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #12
               	orr	x2, x3, x2, lsl #13
               	cmp	x0, #0x0
               	cset	x3, lt
               	orr	x2, x2, x3, lsl #14
               	lsr	x0, x0, #63
               	orr	x0, x2, x0, lsl #15
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	orr	x0, x0, #0x10000000000
               	ret

<below_4_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	ldr	x1, [sp]
               	cmp	x1, #0x0
               	cset	x1, eq
               	ldr	x2, [sp]
               	cmp	x2, #0x0
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #1
               	ldr	x2, [sp]
               	cmp	x2, #0x3
               	cset	x2, hi
               	orr	x1, x1, x2, lsl #2
               	ldr	x2, [sp]
               	cmp	x2, #0x4
               	cset	x2, hs
               	orr	x1, x1, x2, lsl #3
               	ldr	x2, [sp]
               	add	x2, x2, #0x1
               	ldr	x3, [sp]
               	cmp	x2, x3
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #4
               	ldr	x2, [sp]
               	add	x2, x2, #0x1
               	ldr	x3, [sp]
               	cmp	x2, x3
               	cset	x2, hi
               	orr	x1, x1, x2, lsl #5
               	ldr	x2, [sp]
               	sub	x2, x2, #0x1
               	cmp	x2, #0x3
               	cset	x2, hs
               	orr	x1, x1, x2, lsl #6
               	ldr	x2, [sp]
               	sub	x2, x2, #0x4
               	cmp	x2, #0xa
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #7
               	ldr	x2, [sp]
               	add	x2, x2, #0x3
               	cmp	x2, #0x7
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #8
               	ldr	x2, [sp]
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, ls
               	orr	x1, x1, x2, lsl #9
               	ldr	x2, [sp]
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #10
               	ldr	x2, [sp, #0x8]
               	cmp	x2, #0x0
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #11
               	ldr	x2, [sp, #0x8]
               	sub	x2, x2, #0x1
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #12
               	ldr	x2, [sp]
               	cmn	x2, #0x1
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #13
               	ldr	x2, [sp]
               	cmp	x2, #0x0
               	cset	x2, lt
               	orr	x1, x1, x2, lsl #14
               	ldr	x2, [sp]
               	lsr	x2, x2, #63
               	orr	x1, x1, x2, lsl #15
               	ldr	x2, [sp, #0x8]
               	add	x2, x2, #0x1
               	cmp	x2, #0x0
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #16
               	orr	x2, x1, #0x10000000000
               	cmp	x0, #0x4
               	csel	x0, x1, x2, lo
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<above_a_negative>:
               	cmn	x0, #0x3
               	b.ls	<addr>
               	add	x3, x0, #0x1
               	cmn	x0, #0x1
               	cset	x2, eq
               	lsl	x4, x2, #4
               	orr	x4, x4, #0xe
               	cmp	x3, x0
               	cset	x3, hi
               	orr	x3, x4, x3, lsl #5
               	orr	x3, x3, #0x40
               	add	x4, x0, #0x3
               	cmp	x4, #0x7
               	cset	x4, eq
               	orr	x3, x3, x4, lsl #8
               	cmp	x0, x1
               	cset	x4, ls
               	orr	x3, x3, x4, lsl #9
               	cmp	x0, x1
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #10
               	cmp	x1, #0x0
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #11
               	sub	x4, x1, #0x1
               	cmp	x4, x1
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #12
               	orr	x2, x3, x2, lsl #13
               	cmp	x0, #0x0
               	cset	x3, lt
               	orr	x2, x2, x3, lsl #14
               	lsr	x0, x0, #63
               	orr	x0, x2, x0, lsl #15
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	ret
               	cmp	x0, #0x0
               	cset	x2, eq
               	cmp	x0, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #1
               	cmp	x0, #0x3
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #2
               	cmp	x0, #0x4
               	cset	x3, hs
               	orr	x2, x2, x3, lsl #3
               	add	x3, x0, #0x1
               	cmp	x3, x0
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #5
               	sub	x3, x0, #0x1
               	cmp	x3, #0x3
               	cset	x3, hs
               	orr	x2, x2, x3, lsl #6
               	sub	x3, x0, #0x4
               	cmp	x3, #0xa
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #7
               	add	x3, x0, #0x3
               	cmp	x3, #0x7
               	cset	x3, eq
               	orr	x2, x2, x3, lsl #8
               	cmp	x0, x1
               	cset	x3, ls
               	orr	x2, x2, x3, lsl #9
               	cmp	x0, x1
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #10
               	cmp	x1, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #11
               	sub	x3, x1, #0x1
               	cmp	x3, x1
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #12
               	cmp	x0, #0x0
               	cset	x3, lt
               	orr	x2, x2, x3, lsl #14
               	lsr	x0, x0, #63
               	orr	x0, x2, x0, lsl #15
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	orr	x0, x0, #0x10000000000
               	ret

<above_a_negative_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	ldr	x1, [sp]
               	cmp	x1, #0x0
               	cset	x1, eq
               	ldr	x2, [sp]
               	cmp	x2, #0x0
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #1
               	ldr	x2, [sp]
               	cmp	x2, #0x3
               	cset	x2, hi
               	orr	x1, x1, x2, lsl #2
               	ldr	x2, [sp]
               	cmp	x2, #0x4
               	cset	x2, hs
               	orr	x1, x1, x2, lsl #3
               	ldr	x2, [sp]
               	add	x2, x2, #0x1
               	ldr	x3, [sp]
               	cmp	x2, x3
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #4
               	ldr	x2, [sp]
               	add	x2, x2, #0x1
               	ldr	x3, [sp]
               	cmp	x2, x3
               	cset	x2, hi
               	orr	x1, x1, x2, lsl #5
               	ldr	x2, [sp]
               	sub	x2, x2, #0x1
               	cmp	x2, #0x3
               	cset	x2, hs
               	orr	x1, x1, x2, lsl #6
               	ldr	x2, [sp]
               	sub	x2, x2, #0x4
               	cmp	x2, #0xa
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #7
               	ldr	x2, [sp]
               	add	x2, x2, #0x3
               	cmp	x2, #0x7
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #8
               	ldr	x2, [sp]
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, ls
               	orr	x1, x1, x2, lsl #9
               	ldr	x2, [sp]
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #10
               	ldr	x2, [sp, #0x8]
               	cmp	x2, #0x0
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #11
               	ldr	x2, [sp, #0x8]
               	sub	x2, x2, #0x1
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #12
               	ldr	x2, [sp]
               	cmn	x2, #0x1
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #13
               	ldr	x2, [sp]
               	cmp	x2, #0x0
               	cset	x2, lt
               	orr	x1, x1, x2, lsl #14
               	ldr	x2, [sp]
               	lsr	x2, x2, #63
               	orr	x1, x1, x2, lsl #15
               	ldr	x2, [sp, #0x8]
               	add	x2, x2, #0x1
               	cmp	x2, #0x0
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #16
               	orr	x2, x1, #0x10000000000
               	cmn	x0, #0x3
               	csel	x0, x1, x2, hi
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<at_least_2_63>:
               	mov	x17, #-0x8000000000000000 // =-9223372036854775808
               	cmp	x0, x17
               	b.lo	<addr>
               	add	x3, x0, #0x1
               	cmn	x0, #0x1
               	cset	x2, eq
               	lsl	x4, x2, #4
               	orr	x4, x4, #0xe
               	cmp	x3, x0
               	cset	x3, hi
               	orr	x3, x4, x3, lsl #5
               	orr	x3, x3, #0x40
               	add	x4, x0, #0x3
               	cmp	x4, #0x7
               	cset	x4, eq
               	orr	x3, x3, x4, lsl #8
               	cmp	x0, x1
               	cset	x4, ls
               	orr	x3, x3, x4, lsl #9
               	cmp	x0, x1
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #10
               	cmp	x1, #0x0
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #11
               	sub	x4, x1, #0x1
               	cmp	x4, x1
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #12
               	orr	x2, x3, x2, lsl #13
               	cmp	x0, #0x0
               	cset	x3, lt
               	orr	x2, x2, x3, lsl #14
               	lsr	x0, x0, #63
               	orr	x0, x2, x0, lsl #15
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	ret
               	cmp	x0, #0x0
               	cset	x2, eq
               	cmp	x0, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #1
               	cmp	x0, #0x3
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #2
               	cmp	x0, #0x4
               	cset	x3, hs
               	orr	x2, x2, x3, lsl #3
               	add	x3, x0, #0x1
               	cmp	x3, x0
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #5
               	sub	x3, x0, #0x1
               	cmp	x3, #0x3
               	cset	x3, hs
               	orr	x2, x2, x3, lsl #6
               	sub	x3, x0, #0x4
               	cmp	x3, #0xa
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #7
               	add	x3, x0, #0x3
               	cmp	x3, #0x7
               	cset	x3, eq
               	orr	x2, x2, x3, lsl #8
               	cmp	x0, x1
               	cset	x3, ls
               	orr	x2, x2, x3, lsl #9
               	cmp	x0, x1
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #10
               	cmp	x1, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #11
               	sub	x3, x1, #0x1
               	cmp	x3, x1
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #12
               	cmp	x0, #0x0
               	cset	x3, lt
               	orr	x2, x2, x3, lsl #14
               	lsr	x0, x0, #63
               	orr	x0, x2, x0, lsl #15
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	orr	x0, x0, #0x10000000000
               	ret

<at_least_2_63_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	ldr	x1, [sp]
               	cmp	x1, #0x0
               	cset	x1, eq
               	ldr	x2, [sp]
               	cmp	x2, #0x0
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #1
               	ldr	x2, [sp]
               	cmp	x2, #0x3
               	cset	x2, hi
               	orr	x1, x1, x2, lsl #2
               	ldr	x2, [sp]
               	cmp	x2, #0x4
               	cset	x2, hs
               	orr	x1, x1, x2, lsl #3
               	ldr	x2, [sp]
               	add	x2, x2, #0x1
               	ldr	x3, [sp]
               	cmp	x2, x3
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #4
               	ldr	x2, [sp]
               	add	x2, x2, #0x1
               	ldr	x3, [sp]
               	cmp	x2, x3
               	cset	x2, hi
               	orr	x1, x1, x2, lsl #5
               	ldr	x2, [sp]
               	sub	x2, x2, #0x1
               	cmp	x2, #0x3
               	cset	x2, hs
               	orr	x1, x1, x2, lsl #6
               	ldr	x2, [sp]
               	sub	x2, x2, #0x4
               	cmp	x2, #0xa
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #7
               	ldr	x2, [sp]
               	add	x2, x2, #0x3
               	cmp	x2, #0x7
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #8
               	ldr	x2, [sp]
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, ls
               	orr	x1, x1, x2, lsl #9
               	ldr	x2, [sp]
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #10
               	ldr	x2, [sp, #0x8]
               	cmp	x2, #0x0
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #11
               	ldr	x2, [sp, #0x8]
               	sub	x2, x2, #0x1
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #12
               	ldr	x2, [sp]
               	cmn	x2, #0x1
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #13
               	ldr	x2, [sp]
               	cmp	x2, #0x0
               	cset	x2, lt
               	orr	x1, x1, x2, lsl #14
               	ldr	x2, [sp]
               	lsr	x2, x2, #63
               	orr	x1, x1, x2, lsl #15
               	ldr	x2, [sp, #0x8]
               	add	x2, x2, #0x1
               	cmp	x2, #0x0
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #16
               	orr	x2, x1, #0x10000000000
               	mov	x17, #-0x8000000000000000 // =-9223372036854775808
               	cmp	x0, x17
               	csel	x0, x1, x2, hs
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<less>:
               	cmp	x0, x1
               	b.hs	<addr>
               	cmp	x0, #0x0
               	cset	x2, eq
               	cmp	x0, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #1
               	cmp	x0, #0x3
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #2
               	cmp	x0, #0x4
               	cset	x3, hs
               	orr	x2, x2, x3, lsl #3
               	add	x3, x0, #0x1
               	cmp	x3, x0
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #5
               	sub	x3, x0, #0x1
               	cmp	x3, #0x3
               	cset	x3, hs
               	orr	x2, x2, x3, lsl #6
               	sub	x3, x0, #0x4
               	cmp	x3, #0xa
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #7
               	add	x3, x0, #0x3
               	cmp	x3, #0x7
               	cset	x3, eq
               	orr	x2, x2, x3, lsl #8
               	orr	x2, x2, #0x200
               	orr	x2, x2, #0x400
               	orr	x2, x2, #0x800
               	sub	x3, x1, #0x1
               	cmp	x3, x1
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #12
               	cmp	x0, #0x0
               	cset	x3, lt
               	orr	x2, x2, x3, lsl #14
               	lsr	x0, x0, #63
               	orr	x0, x2, x0, lsl #15
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	ret
               	cmp	x0, #0x0
               	cset	x2, eq
               	cmp	x0, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #1
               	cmp	x0, #0x3
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #2
               	cmp	x0, #0x4
               	cset	x3, hs
               	orr	x3, x2, x3, lsl #3
               	add	x4, x0, #0x1
               	cmn	x0, #0x1
               	cset	x2, eq
               	orr	x3, x3, x2, lsl #4
               	cmp	x4, x0
               	cset	x4, hi
               	orr	x3, x3, x4, lsl #5
               	sub	x4, x0, #0x1
               	cmp	x4, #0x3
               	cset	x4, hs
               	orr	x3, x3, x4, lsl #6
               	sub	x4, x0, #0x4
               	cmp	x4, #0xa
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #7
               	add	x4, x0, #0x3
               	cmp	x4, #0x7
               	cset	x4, eq
               	orr	x3, x3, x4, lsl #8
               	cmp	x0, x1
               	cset	x4, ls
               	orr	x3, x3, x4, lsl #9
               	cmp	x0, x1
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #10
               	cmp	x1, #0x0
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #11
               	sub	x4, x1, #0x1
               	cmp	x4, x1
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #12
               	orr	x2, x3, x2, lsl #13
               	cmp	x0, #0x0
               	cset	x3, lt
               	orr	x2, x2, x3, lsl #14
               	lsr	x0, x0, #63
               	orr	x0, x2, x0, lsl #15
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	orr	x0, x0, #0x10000000000
               	ret

<less_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	ldr	x2, [sp]
               	cmp	x2, #0x0
               	cset	x2, eq
               	ldr	x3, [sp]
               	cmp	x3, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #1
               	ldr	x3, [sp]
               	cmp	x3, #0x3
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #2
               	ldr	x3, [sp]
               	cmp	x3, #0x4
               	cset	x3, hs
               	orr	x2, x2, x3, lsl #3
               	ldr	x3, [sp]
               	add	x3, x3, #0x1
               	ldr	x4, [sp]
               	cmp	x3, x4
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #4
               	ldr	x3, [sp]
               	add	x3, x3, #0x1
               	ldr	x4, [sp]
               	cmp	x3, x4
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #5
               	ldr	x3, [sp]
               	sub	x3, x3, #0x1
               	cmp	x3, #0x3
               	cset	x3, hs
               	orr	x2, x2, x3, lsl #6
               	ldr	x3, [sp]
               	sub	x3, x3, #0x4
               	cmp	x3, #0xa
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #7
               	ldr	x3, [sp]
               	add	x3, x3, #0x3
               	cmp	x3, #0x7
               	cset	x3, eq
               	orr	x2, x2, x3, lsl #8
               	ldr	x3, [sp]
               	ldr	x4, [sp, #0x8]
               	cmp	x3, x4
               	cset	x3, ls
               	orr	x2, x2, x3, lsl #9
               	ldr	x3, [sp]
               	ldr	x4, [sp, #0x8]
               	cmp	x3, x4
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #10
               	ldr	x3, [sp, #0x8]
               	cmp	x3, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #11
               	ldr	x3, [sp, #0x8]
               	sub	x3, x3, #0x1
               	ldr	x4, [sp, #0x8]
               	cmp	x3, x4
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #12
               	ldr	x3, [sp]
               	cmn	x3, #0x1
               	cset	x3, eq
               	orr	x2, x2, x3, lsl #13
               	ldr	x3, [sp]
               	cmp	x3, #0x0
               	cset	x3, lt
               	orr	x2, x2, x3, lsl #14
               	ldr	x3, [sp]
               	lsr	x3, x3, #63
               	orr	x2, x2, x3, lsl #15
               	ldr	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	cmp	x3, #0x0
               	cset	x3, eq
               	orr	x2, x2, x3, lsl #16
               	orr	x3, x2, #0x10000000000
               	cmp	x0, x1
               	csel	x0, x2, x3, lo
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<at_most>:
               	cmp	x0, x1
               	b.hi	<addr>
               	cmp	x0, #0x0
               	cset	x2, eq
               	cmp	x0, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #1
               	cmp	x0, #0x3
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #2
               	cmp	x0, #0x4
               	cset	x3, hs
               	orr	x3, x2, x3, lsl #3
               	add	x4, x0, #0x1
               	cmn	x0, #0x1
               	cset	x2, eq
               	orr	x3, x3, x2, lsl #4
               	cmp	x4, x0
               	cset	x4, hi
               	orr	x3, x3, x4, lsl #5
               	sub	x4, x0, #0x1
               	cmp	x4, #0x3
               	cset	x4, hs
               	orr	x3, x3, x4, lsl #6
               	sub	x4, x0, #0x4
               	cmp	x4, #0xa
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #7
               	add	x4, x0, #0x3
               	cmp	x4, #0x7
               	cset	x4, eq
               	orr	x3, x3, x4, lsl #8
               	orr	x3, x3, #0x200
               	cmp	x0, x1
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #10
               	cmp	x1, #0x0
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #11
               	sub	x4, x1, #0x1
               	cmp	x4, x1
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #12
               	orr	x2, x3, x2, lsl #13
               	cmp	x0, #0x0
               	cset	x3, lt
               	orr	x2, x2, x3, lsl #14
               	lsr	x0, x0, #63
               	orr	x0, x2, x0, lsl #15
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	ret
               	cmp	x0, #0x3
               	cset	x2, hi
               	lsl	x2, x2, #2
               	orr	x2, x2, #0x2
               	cmp	x0, #0x4
               	cset	x3, hs
               	orr	x3, x2, x3, lsl #3
               	add	x4, x0, #0x1
               	cmn	x0, #0x1
               	cset	x2, eq
               	orr	x3, x3, x2, lsl #4
               	cmp	x4, x0
               	cset	x4, hi
               	orr	x3, x3, x4, lsl #5
               	sub	x4, x0, #0x1
               	cmp	x4, #0x3
               	cset	x4, hs
               	orr	x3, x3, x4, lsl #6
               	sub	x4, x0, #0x4
               	cmp	x4, #0xa
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #7
               	add	x4, x0, #0x3
               	cmp	x4, #0x7
               	cset	x4, eq
               	orr	x3, x3, x4, lsl #8
               	orr	x3, x3, #0x400
               	cmp	x1, #0x0
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #11
               	sub	x4, x1, #0x1
               	cmp	x4, x1
               	cset	x1, lo
               	orr	x1, x3, x1, lsl #12
               	orr	x1, x1, x2, lsl #13
               	cmp	x0, #0x0
               	cset	x2, lt
               	orr	x1, x1, x2, lsl #14
               	lsr	x0, x0, #63
               	orr	x0, x1, x0, lsl #15
               	orr	x0, x0, #0x10000000000
               	ret

<at_most_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	ldr	x2, [sp]
               	cmp	x2, #0x0
               	cset	x2, eq
               	ldr	x3, [sp]
               	cmp	x3, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #1
               	ldr	x3, [sp]
               	cmp	x3, #0x3
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #2
               	ldr	x3, [sp]
               	cmp	x3, #0x4
               	cset	x3, hs
               	orr	x2, x2, x3, lsl #3
               	ldr	x3, [sp]
               	add	x3, x3, #0x1
               	ldr	x4, [sp]
               	cmp	x3, x4
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #4
               	ldr	x3, [sp]
               	add	x3, x3, #0x1
               	ldr	x4, [sp]
               	cmp	x3, x4
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #5
               	ldr	x3, [sp]
               	sub	x3, x3, #0x1
               	cmp	x3, #0x3
               	cset	x3, hs
               	orr	x2, x2, x3, lsl #6
               	ldr	x3, [sp]
               	sub	x3, x3, #0x4
               	cmp	x3, #0xa
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #7
               	ldr	x3, [sp]
               	add	x3, x3, #0x3
               	cmp	x3, #0x7
               	cset	x3, eq
               	orr	x2, x2, x3, lsl #8
               	ldr	x3, [sp]
               	ldr	x4, [sp, #0x8]
               	cmp	x3, x4
               	cset	x3, ls
               	orr	x2, x2, x3, lsl #9
               	ldr	x3, [sp]
               	ldr	x4, [sp, #0x8]
               	cmp	x3, x4
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #10
               	ldr	x3, [sp, #0x8]
               	cmp	x3, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #11
               	ldr	x3, [sp, #0x8]
               	sub	x3, x3, #0x1
               	ldr	x4, [sp, #0x8]
               	cmp	x3, x4
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #12
               	ldr	x3, [sp]
               	cmn	x3, #0x1
               	cset	x3, eq
               	orr	x2, x2, x3, lsl #13
               	ldr	x3, [sp]
               	cmp	x3, #0x0
               	cset	x3, lt
               	orr	x2, x2, x3, lsl #14
               	ldr	x3, [sp]
               	lsr	x3, x3, #63
               	orr	x2, x2, x3, lsl #15
               	ldr	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	cmp	x3, #0x0
               	cset	x3, eq
               	orr	x2, x2, x3, lsl #16
               	orr	x3, x2, #0x10000000000
               	cmp	x0, x1
               	csel	x0, x2, x3, ls
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<equal>:
               	cmp	x0, x1
               	b.ne	<addr>
               	cmp	x0, #0x0
               	cset	x2, eq
               	cmp	x0, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #1
               	cmp	x0, #0x3
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #2
               	cmp	x0, #0x4
               	cset	x3, hs
               	orr	x3, x2, x3, lsl #3
               	add	x4, x0, #0x1
               	cmn	x0, #0x1
               	cset	x2, eq
               	orr	x3, x3, x2, lsl #4
               	cmp	x4, x0
               	cset	x4, hi
               	orr	x3, x3, x4, lsl #5
               	sub	x4, x0, #0x1
               	cmp	x4, #0x3
               	cset	x4, hs
               	orr	x3, x3, x4, lsl #6
               	sub	x4, x0, #0x4
               	cmp	x4, #0xa
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #7
               	add	x4, x0, #0x3
               	cmp	x4, #0x7
               	cset	x4, eq
               	orr	x3, x3, x4, lsl #8
               	orr	x3, x3, #0x200
               	cmp	x1, #0x0
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #11
               	sub	x4, x1, #0x1
               	cmp	x4, x1
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #12
               	orr	x2, x3, x2, lsl #13
               	cmp	x0, #0x0
               	cset	x3, lt
               	orr	x2, x2, x3, lsl #14
               	lsr	x0, x0, #63
               	orr	x0, x2, x0, lsl #15
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	ret
               	cmp	x0, #0x0
               	cset	x2, eq
               	cmp	x0, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #1
               	cmp	x0, #0x3
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #2
               	cmp	x0, #0x4
               	cset	x3, hs
               	orr	x3, x2, x3, lsl #3
               	add	x4, x0, #0x1
               	cmn	x0, #0x1
               	cset	x2, eq
               	orr	x3, x3, x2, lsl #4
               	cmp	x4, x0
               	cset	x4, hi
               	orr	x3, x3, x4, lsl #5
               	sub	x4, x0, #0x1
               	cmp	x4, #0x3
               	cset	x4, hs
               	orr	x3, x3, x4, lsl #6
               	sub	x4, x0, #0x4
               	cmp	x4, #0xa
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #7
               	add	x4, x0, #0x3
               	cmp	x4, #0x7
               	cset	x4, eq
               	orr	x3, x3, x4, lsl #8
               	cmp	x0, x1
               	cset	x4, ls
               	orr	x3, x3, x4, lsl #9
               	orr	x3, x3, #0x400
               	cmp	x1, #0x0
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #11
               	sub	x4, x1, #0x1
               	cmp	x4, x1
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #12
               	orr	x2, x3, x2, lsl #13
               	cmp	x0, #0x0
               	cset	x3, lt
               	orr	x2, x2, x3, lsl #14
               	lsr	x0, x0, #63
               	orr	x0, x2, x0, lsl #15
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	orr	x0, x0, #0x10000000000
               	ret

<equal_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	ldr	x2, [sp]
               	cmp	x2, #0x0
               	cset	x2, eq
               	ldr	x3, [sp]
               	cmp	x3, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #1
               	ldr	x3, [sp]
               	cmp	x3, #0x3
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #2
               	ldr	x3, [sp]
               	cmp	x3, #0x4
               	cset	x3, hs
               	orr	x2, x2, x3, lsl #3
               	ldr	x3, [sp]
               	add	x3, x3, #0x1
               	ldr	x4, [sp]
               	cmp	x3, x4
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #4
               	ldr	x3, [sp]
               	add	x3, x3, #0x1
               	ldr	x4, [sp]
               	cmp	x3, x4
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #5
               	ldr	x3, [sp]
               	sub	x3, x3, #0x1
               	cmp	x3, #0x3
               	cset	x3, hs
               	orr	x2, x2, x3, lsl #6
               	ldr	x3, [sp]
               	sub	x3, x3, #0x4
               	cmp	x3, #0xa
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #7
               	ldr	x3, [sp]
               	add	x3, x3, #0x3
               	cmp	x3, #0x7
               	cset	x3, eq
               	orr	x2, x2, x3, lsl #8
               	ldr	x3, [sp]
               	ldr	x4, [sp, #0x8]
               	cmp	x3, x4
               	cset	x3, ls
               	orr	x2, x2, x3, lsl #9
               	ldr	x3, [sp]
               	ldr	x4, [sp, #0x8]
               	cmp	x3, x4
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #10
               	ldr	x3, [sp, #0x8]
               	cmp	x3, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #11
               	ldr	x3, [sp, #0x8]
               	sub	x3, x3, #0x1
               	ldr	x4, [sp, #0x8]
               	cmp	x3, x4
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #12
               	ldr	x3, [sp]
               	cmn	x3, #0x1
               	cset	x3, eq
               	orr	x2, x2, x3, lsl #13
               	ldr	x3, [sp]
               	cmp	x3, #0x0
               	cset	x3, lt
               	orr	x2, x2, x3, lsl #14
               	ldr	x3, [sp]
               	lsr	x3, x3, #63
               	orr	x2, x2, x3, lsl #15
               	ldr	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	cmp	x3, #0x0
               	cset	x3, eq
               	orr	x2, x2, x3, lsl #16
               	orr	x3, x2, #0x10000000000
               	cmp	x0, x1
               	csel	x0, x2, x3, eq
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<not_zero>:
               	cbz	x0, <addr>
               	cmp	x0, #0x3
               	cset	x2, hi
               	lsl	x2, x2, #2
               	orr	x2, x2, #0x2
               	cmp	x0, #0x4
               	cset	x3, hs
               	orr	x3, x2, x3, lsl #3
               	add	x4, x0, #0x1
               	cmn	x0, #0x1
               	cset	x2, eq
               	orr	x3, x3, x2, lsl #4
               	cmp	x4, x0
               	cset	x4, hi
               	orr	x3, x3, x4, lsl #5
               	sub	x4, x0, #0x1
               	cmp	x4, #0x3
               	cset	x4, hs
               	orr	x3, x3, x4, lsl #6
               	sub	x4, x0, #0x4
               	cmp	x4, #0xa
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #7
               	add	x4, x0, #0x3
               	cmp	x4, #0x7
               	cset	x4, eq
               	orr	x3, x3, x4, lsl #8
               	cmp	x0, x1
               	cset	x4, ls
               	orr	x3, x3, x4, lsl #9
               	cmp	x0, x1
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #10
               	cmp	x1, #0x0
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #11
               	sub	x4, x1, #0x1
               	cmp	x4, x1
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #12
               	orr	x2, x3, x2, lsl #13
               	cmp	x0, #0x0
               	cset	x3, lt
               	orr	x2, x2, x3, lsl #14
               	lsr	x0, x0, #63
               	orr	x0, x2, x0, lsl #15
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	ret
               	cmp	x0, x1
               	cset	x0, ne
               	mov	x2, #0x261              // =609
               	orr	x0, x2, x0, lsl #10
               	cmp	x1, #0x0
               	cset	x2, ne
               	orr	x0, x0, x2, lsl #11
               	sub	x2, x1, #0x1
               	cmp	x2, x1
               	cset	x2, lo
               	orr	x0, x0, x2, lsl #12
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	orr	x0, x0, #0x10000000000
               	ret

<not_zero_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	ldr	x1, [sp]
               	cmp	x1, #0x0
               	cset	x1, eq
               	ldr	x2, [sp]
               	cmp	x2, #0x0
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #1
               	ldr	x2, [sp]
               	cmp	x2, #0x3
               	cset	x2, hi
               	orr	x1, x1, x2, lsl #2
               	ldr	x2, [sp]
               	cmp	x2, #0x4
               	cset	x2, hs
               	orr	x1, x1, x2, lsl #3
               	ldr	x2, [sp]
               	add	x2, x2, #0x1
               	ldr	x3, [sp]
               	cmp	x2, x3
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #4
               	ldr	x2, [sp]
               	add	x2, x2, #0x1
               	ldr	x3, [sp]
               	cmp	x2, x3
               	cset	x2, hi
               	orr	x1, x1, x2, lsl #5
               	ldr	x2, [sp]
               	sub	x2, x2, #0x1
               	cmp	x2, #0x3
               	cset	x2, hs
               	orr	x1, x1, x2, lsl #6
               	ldr	x2, [sp]
               	sub	x2, x2, #0x4
               	cmp	x2, #0xa
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #7
               	ldr	x2, [sp]
               	add	x2, x2, #0x3
               	cmp	x2, #0x7
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #8
               	ldr	x2, [sp]
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, ls
               	orr	x1, x1, x2, lsl #9
               	ldr	x2, [sp]
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #10
               	ldr	x2, [sp, #0x8]
               	cmp	x2, #0x0
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #11
               	ldr	x2, [sp, #0x8]
               	sub	x2, x2, #0x1
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #12
               	ldr	x2, [sp]
               	cmn	x2, #0x1
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #13
               	ldr	x2, [sp]
               	cmp	x2, #0x0
               	cset	x2, lt
               	orr	x1, x1, x2, lsl #14
               	ldr	x2, [sp]
               	lsr	x2, x2, #63
               	orr	x1, x1, x2, lsl #15
               	ldr	x2, [sp, #0x8]
               	add	x2, x2, #0x1
               	cmp	x2, #0x0
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #16
               	orr	x2, x1, #0x10000000000
               	cmp	x0, #0x0
               	csel	x0, x1, x2, ne
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<not_all_ones>:
               	cmn	x0, #0x1
               	b.eq	<addr>
               	cmp	x0, #0x0
               	cset	x2, eq
               	cmp	x0, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #1
               	cmp	x0, #0x3
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #2
               	cmp	x0, #0x4
               	cset	x3, hs
               	orr	x2, x2, x3, lsl #3
               	add	x3, x0, #0x1
               	cmp	x3, x0
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #5
               	sub	x3, x0, #0x1
               	cmp	x3, #0x3
               	cset	x3, hs
               	orr	x2, x2, x3, lsl #6
               	sub	x3, x0, #0x4
               	cmp	x3, #0xa
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #7
               	add	x3, x0, #0x3
               	cmp	x3, #0x7
               	cset	x3, eq
               	orr	x2, x2, x3, lsl #8
               	cmp	x0, x1
               	cset	x3, ls
               	orr	x2, x2, x3, lsl #9
               	cmp	x0, x1
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #10
               	cmp	x1, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #11
               	sub	x3, x1, #0x1
               	cmp	x3, x1
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #12
               	cmp	x0, #0x0
               	cset	x3, lt
               	orr	x2, x2, x3, lsl #14
               	lsr	x0, x0, #63
               	orr	x0, x2, x0, lsl #15
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	ret
               	cmp	x0, x1
               	cset	x2, ls
               	mov	x3, #0x5e               // =94
               	orr	x2, x3, x2, lsl #9
               	cmp	x0, x1
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #10
               	cmp	x1, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #11
               	sub	x3, x1, #0x1
               	cmp	x3, x1
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #12
               	orr	x2, x2, #0x2000
               	orr	x2, x2, #0x4000
               	lsr	x0, x0, #63
               	orr	x0, x2, x0, lsl #15
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	orr	x0, x0, #0x10000000000
               	ret

<not_all_ones_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	ldr	x1, [sp]
               	cmp	x1, #0x0
               	cset	x1, eq
               	ldr	x2, [sp]
               	cmp	x2, #0x0
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #1
               	ldr	x2, [sp]
               	cmp	x2, #0x3
               	cset	x2, hi
               	orr	x1, x1, x2, lsl #2
               	ldr	x2, [sp]
               	cmp	x2, #0x4
               	cset	x2, hs
               	orr	x1, x1, x2, lsl #3
               	ldr	x2, [sp]
               	add	x2, x2, #0x1
               	ldr	x3, [sp]
               	cmp	x2, x3
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #4
               	ldr	x2, [sp]
               	add	x2, x2, #0x1
               	ldr	x3, [sp]
               	cmp	x2, x3
               	cset	x2, hi
               	orr	x1, x1, x2, lsl #5
               	ldr	x2, [sp]
               	sub	x2, x2, #0x1
               	cmp	x2, #0x3
               	cset	x2, hs
               	orr	x1, x1, x2, lsl #6
               	ldr	x2, [sp]
               	sub	x2, x2, #0x4
               	cmp	x2, #0xa
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #7
               	ldr	x2, [sp]
               	add	x2, x2, #0x3
               	cmp	x2, #0x7
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #8
               	ldr	x2, [sp]
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, ls
               	orr	x1, x1, x2, lsl #9
               	ldr	x2, [sp]
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #10
               	ldr	x2, [sp, #0x8]
               	cmp	x2, #0x0
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #11
               	ldr	x2, [sp, #0x8]
               	sub	x2, x2, #0x1
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #12
               	ldr	x2, [sp]
               	cmn	x2, #0x1
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #13
               	ldr	x2, [sp]
               	cmp	x2, #0x0
               	cset	x2, lt
               	orr	x1, x1, x2, lsl #14
               	ldr	x2, [sp]
               	lsr	x2, x2, #63
               	orr	x1, x1, x2, lsl #15
               	ldr	x2, [sp, #0x8]
               	add	x2, x2, #0x1
               	cmp	x2, #0x0
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #16
               	orr	x2, x1, #0x10000000000
               	cmn	x0, #0x1
               	csel	x0, x1, x2, ne
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<next_not_zero>:
               	add	x2, x0, #0x1
               	cbz	x2, <addr>
               	cmp	x0, #0x0
               	cset	x3, eq
               	cmp	x0, #0x0
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #1
               	cmp	x0, #0x3
               	cset	x4, hi
               	orr	x3, x3, x4, lsl #2
               	cmp	x0, #0x4
               	cset	x4, hs
               	orr	x3, x3, x4, lsl #3
               	cmp	x2, x0
               	cset	x2, hi
               	orr	x2, x3, x2, lsl #5
               	sub	x3, x0, #0x1
               	cmp	x3, #0x3
               	cset	x3, hs
               	orr	x2, x2, x3, lsl #6
               	sub	x3, x0, #0x4
               	cmp	x3, #0xa
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #7
               	add	x3, x0, #0x3
               	cmp	x3, #0x7
               	cset	x3, eq
               	orr	x2, x2, x3, lsl #8
               	cmp	x0, x1
               	cset	x3, ls
               	orr	x2, x2, x3, lsl #9
               	cmp	x0, x1
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #10
               	cmp	x1, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #11
               	sub	x3, x1, #0x1
               	cmp	x3, x1
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #12
               	cmp	x0, #0x0
               	cset	x3, lt
               	orr	x2, x2, x3, lsl #14
               	lsr	x0, x0, #63
               	orr	x0, x2, x0, lsl #15
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	ret
               	cmp	x0, x1
               	cset	x2, ls
               	mov	x3, #0x5e               // =94
               	orr	x2, x3, x2, lsl #9
               	cmp	x0, x1
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #10
               	cmp	x1, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #11
               	sub	x3, x1, #0x1
               	cmp	x3, x1
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #12
               	orr	x2, x2, #0x2000
               	orr	x2, x2, #0x4000
               	lsr	x0, x0, #63
               	orr	x0, x2, x0, lsl #15
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	orr	x0, x0, #0x10000000000
               	ret

<next_not_zero_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	ldr	x1, [sp]
               	cmp	x1, #0x0
               	cset	x1, eq
               	ldr	x2, [sp]
               	cmp	x2, #0x0
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #1
               	ldr	x2, [sp]
               	cmp	x2, #0x3
               	cset	x2, hi
               	orr	x1, x1, x2, lsl #2
               	ldr	x2, [sp]
               	cmp	x2, #0x4
               	cset	x2, hs
               	orr	x1, x1, x2, lsl #3
               	ldr	x2, [sp]
               	add	x2, x2, #0x1
               	ldr	x3, [sp]
               	cmp	x2, x3
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #4
               	ldr	x2, [sp]
               	add	x2, x2, #0x1
               	ldr	x3, [sp]
               	cmp	x2, x3
               	cset	x2, hi
               	orr	x1, x1, x2, lsl #5
               	ldr	x2, [sp]
               	sub	x2, x2, #0x1
               	cmp	x2, #0x3
               	cset	x2, hs
               	orr	x1, x1, x2, lsl #6
               	ldr	x2, [sp]
               	sub	x2, x2, #0x4
               	cmp	x2, #0xa
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #7
               	ldr	x2, [sp]
               	add	x2, x2, #0x3
               	cmp	x2, #0x7
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #8
               	ldr	x2, [sp]
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, ls
               	orr	x1, x1, x2, lsl #9
               	ldr	x2, [sp]
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #10
               	ldr	x2, [sp, #0x8]
               	cmp	x2, #0x0
               	cset	x2, ne
               	orr	x1, x1, x2, lsl #11
               	ldr	x2, [sp, #0x8]
               	sub	x2, x2, #0x1
               	ldr	x3, [sp, #0x8]
               	cmp	x2, x3
               	cset	x2, lo
               	orr	x1, x1, x2, lsl #12
               	ldr	x2, [sp]
               	cmn	x2, #0x1
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #13
               	ldr	x2, [sp]
               	cmp	x2, #0x0
               	cset	x2, lt
               	orr	x1, x1, x2, lsl #14
               	ldr	x2, [sp]
               	lsr	x2, x2, #63
               	orr	x1, x1, x2, lsl #15
               	ldr	x2, [sp, #0x8]
               	add	x2, x2, #0x1
               	cmp	x2, #0x0
               	cset	x2, eq
               	orr	x1, x1, x2, lsl #16
               	add	x0, x0, #0x1
               	orr	x2, x1, #0x10000000000
               	cmp	x0, #0x0
               	csel	x0, x1, x2, ne
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<signed_less>:
               	cmp	x0, x1
               	b.ge	<addr>
               	cmp	x0, #0x0
               	cset	x2, eq
               	cmp	x0, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #1
               	cmp	x0, #0x3
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #2
               	cmp	x0, #0x4
               	cset	x3, hs
               	orr	x3, x2, x3, lsl #3
               	add	x4, x0, #0x1
               	cmn	x0, #0x1
               	cset	x2, eq
               	orr	x3, x3, x2, lsl #4
               	cmp	x4, x0
               	cset	x4, hi
               	orr	x3, x3, x4, lsl #5
               	sub	x4, x0, #0x1
               	cmp	x4, #0x3
               	cset	x4, hs
               	orr	x3, x3, x4, lsl #6
               	sub	x4, x0, #0x4
               	cmp	x4, #0xa
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #7
               	add	x4, x0, #0x3
               	cmp	x4, #0x7
               	cset	x4, eq
               	orr	x3, x3, x4, lsl #8
               	cmp	x0, x1
               	cset	x4, ls
               	orr	x3, x3, x4, lsl #9
               	orr	x3, x3, #0x400
               	cmp	x1, #0x0
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #11
               	sub	x4, x1, #0x1
               	cmp	x4, x1
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #12
               	orr	x2, x3, x2, lsl #13
               	cmp	x0, #0x0
               	cset	x3, lt
               	orr	x2, x2, x3, lsl #14
               	lsr	x0, x0, #63
               	orr	x0, x2, x0, lsl #15
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	ret
               	cmp	x0, #0x0
               	cset	x2, eq
               	cmp	x0, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #1
               	cmp	x0, #0x3
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #2
               	cmp	x0, #0x4
               	cset	x3, hs
               	orr	x3, x2, x3, lsl #3
               	add	x4, x0, #0x1
               	cmn	x0, #0x1
               	cset	x2, eq
               	orr	x3, x3, x2, lsl #4
               	cmp	x4, x0
               	cset	x4, hi
               	orr	x3, x3, x4, lsl #5
               	sub	x4, x0, #0x1
               	cmp	x4, #0x3
               	cset	x4, hs
               	orr	x3, x3, x4, lsl #6
               	sub	x4, x0, #0x4
               	cmp	x4, #0xa
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #7
               	add	x4, x0, #0x3
               	cmp	x4, #0x7
               	cset	x4, eq
               	orr	x3, x3, x4, lsl #8
               	cmp	x0, x1
               	cset	x4, ls
               	orr	x3, x3, x4, lsl #9
               	cmp	x0, x1
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #10
               	cmp	x1, #0x0
               	cset	x4, ne
               	orr	x3, x3, x4, lsl #11
               	sub	x4, x1, #0x1
               	cmp	x4, x1
               	cset	x4, lo
               	orr	x3, x3, x4, lsl #12
               	orr	x2, x3, x2, lsl #13
               	cmp	x0, #0x0
               	cset	x3, lt
               	orr	x2, x2, x3, lsl #14
               	lsr	x0, x0, #63
               	orr	x0, x2, x0, lsl #15
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x1, eq
               	orr	x0, x0, x1, lsl #16
               	orr	x0, x0, #0x10000000000
               	ret

<signed_less_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	ldr	x2, [sp]
               	cmp	x2, #0x0
               	cset	x2, eq
               	ldr	x3, [sp]
               	cmp	x3, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #1
               	ldr	x3, [sp]
               	cmp	x3, #0x3
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #2
               	ldr	x3, [sp]
               	cmp	x3, #0x4
               	cset	x3, hs
               	orr	x2, x2, x3, lsl #3
               	ldr	x3, [sp]
               	add	x3, x3, #0x1
               	ldr	x4, [sp]
               	cmp	x3, x4
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #4
               	ldr	x3, [sp]
               	add	x3, x3, #0x1
               	ldr	x4, [sp]
               	cmp	x3, x4
               	cset	x3, hi
               	orr	x2, x2, x3, lsl #5
               	ldr	x3, [sp]
               	sub	x3, x3, #0x1
               	cmp	x3, #0x3
               	cset	x3, hs
               	orr	x2, x2, x3, lsl #6
               	ldr	x3, [sp]
               	sub	x3, x3, #0x4
               	cmp	x3, #0xa
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #7
               	ldr	x3, [sp]
               	add	x3, x3, #0x3
               	cmp	x3, #0x7
               	cset	x3, eq
               	orr	x2, x2, x3, lsl #8
               	ldr	x3, [sp]
               	ldr	x4, [sp, #0x8]
               	cmp	x3, x4
               	cset	x3, ls
               	orr	x2, x2, x3, lsl #9
               	ldr	x3, [sp]
               	ldr	x4, [sp, #0x8]
               	cmp	x3, x4
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #10
               	ldr	x3, [sp, #0x8]
               	cmp	x3, #0x0
               	cset	x3, ne
               	orr	x2, x2, x3, lsl #11
               	ldr	x3, [sp, #0x8]
               	sub	x3, x3, #0x1
               	ldr	x4, [sp, #0x8]
               	cmp	x3, x4
               	cset	x3, lo
               	orr	x2, x2, x3, lsl #12
               	ldr	x3, [sp]
               	cmn	x3, #0x1
               	cset	x3, eq
               	orr	x2, x2, x3, lsl #13
               	ldr	x3, [sp]
               	cmp	x3, #0x0
               	cset	x3, lt
               	orr	x2, x2, x3, lsl #14
               	ldr	x3, [sp]
               	lsr	x3, x3, #63
               	orr	x2, x2, x3, lsl #15
               	ldr	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	cmp	x3, #0x0
               	cset	x3, eq
               	orr	x2, x2, x3, lsl #16
               	orr	x3, x2, #0x10000000000
               	cmp	x0, x1
               	csel	x0, x2, x3, lt
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<set>:
               	mov	x0, #0x1                // =1
               	adrp	x1, <page>
               	str	x0, [x1, #0x20]
               	ret

<reread>:
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	cmp	x0, #0x4
               	b.hs	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	cmp	x0, #0x2
               	cset	x20, lo
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	cmp	x0, #0x2
               	cset	x0, lo
               	add	x0, x0, x20, lsl #1
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret

<main>:
               	stp	x20, x21, [sp, #-0x50]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	str	x26, [sp, #0x30]
               	stp	x29, x30, [sp, #0x40]
               	add	x29, sp, #0x40
               	mov	x26, #0x0               // =0
               	mov	x21, x26
               	mov	x20, #0x0               // =0
               	mov	x0, #0x18               // =24
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	madd	x22, x26, x0, x1
               	b	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x190
               	b.ge	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x17, #0xcccd            // =52429
               	movk	x17, #0xccc, lsl #16
               	mul	x1, x20, x17
               	lsr	x1, x1, #32
               	ldr	x23, [x0, x1, lsl #3]
               	mov	x2, #0x14               // =20
               	msub	x1, x1, x2, x20
               	ldr	x24, [x0, x1, lsl #3]
               	ldr	x2, [x22, #0x8]
               	mov	x0, x23
               	mov	x1, x24
               	blr	x2
               	mov	x25, x0
               	ldr	x2, [x22, #0x10]
               	mov	x0, x23
               	mov	x1, x24
               	blr	x2
               	mov	x5, x0
               	cmp	x25, x5
               	b.eq	<addr>
               	ldr	x1, [x22]
               	mov	x2, x23
               	mov	x4, x25
               	mov	x3, x24
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	add	x21, x21, #0x1
               	b	<addr>
               	add	x26, x26, #0x1
               	cmp	w26, #0xc
               	b.lt	<addr>
               	adrp	x0, <page>
               	mov	x1, #0x4                // =4
               	str	x1, [x0, #0x20]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	cmp	w0, #0x1
               	b.eq	<addr>
               	add	x21, x21, #0x1
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cmp	w21, #0x0
               	cset	x0, ne
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
