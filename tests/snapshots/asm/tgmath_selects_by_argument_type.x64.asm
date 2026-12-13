
tgmath_selects_by_argument_type.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<main>:
               	subq	$0x48, %rsp
               	subq	$0x20, %rsp
               	movss	<rip>, %xmm0
               	movl	$0x0, 0x58(%rsp)
               	callq	<addr>
               	movsd	%xmm0, 0x48(%rsp)
               	movsd	<rip>, %xmm0
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	movsd	0x48(%rsp), %xmm14
               	ucomiss	%xmm0, %xmm14
               	jp	<addr>
               	jne	<addr>
               	leaq	0x20(%rsp), %r9
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0x20(%rsp)
               	movq	$0xc000, 0x28(%rsp)     # imm = 0xC000
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	fstpt	0x30(%rsp)
               	leaq	0x30(%rsp), %r9
               	leaq	0x20(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, 0x20(%rsp)
               	movq	$0x4000, 0x28(%rsp)     # imm = 0x4000
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x20, %rsp
               	addq	$0x48, %rsp
               	retq
               	movss	<rip>, %xmm0
               	leaq	0x58(%rsp), %rdi
               	callq	<addr>
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	cmpl	$0x4, 0x58(%rsp)
               	jne	<addr>
               	movss	<rip>, %xmm0
               	movl	$0x2, %edi
               	callq	<addr>
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x20, %rsp
               	addq	$0x48, %rsp
               	retq
               	movss	<rip>, %xmm0
               	callq	<addr>
               	cmpq	$0x3, %rax
               	jne	<addr>
               	movsd	<rip>, %xmm0
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	$0x3, %rax
               	jne	<addr>
               	movss	<rip>, %xmm0
               	callq	<addr>
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x20, %rsp
               	addq	$0x48, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x20, %rsp
               	addq	$0x48, %rsp
               	retq
