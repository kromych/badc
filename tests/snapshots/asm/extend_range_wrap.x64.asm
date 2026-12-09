
extend_range_wrap.x64:	file format elf64-x86-64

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

<guarded>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	leaq	0x1(%rdi), %rcx
               	cmpl	$0x64, %edi
               	cmovlq	%rcx, %rax
               	retq

<uwrap>:
               	xorl	%eax, %eax
               	cmpl	$0x2, %edi
               	je	<addr>
               	movl	%edi, %ecx
               	addq	%rcx, %rax
               	incl	%edi
               	cmpl	$0x2, %edi
               	jne	<addr>
               	retq

<as_ulong>:
               	leal	0x2(%rdi), %eax
               	movl	%eax, %eax
               	retq

<shr4>:
               	leal	0x2(%rdi), %eax
               	movl	%eax, %eax
               	shrq	$0x4, %rax
               	retq

<div3>:
               	leal	0x2(%rdi), %eax
               	movl	%eax, %eax
               	movl	$0xaaaaaaab, %r11d      # imm = 0xAAAAAAAB
               	imulq	%r11, %rax
               	shrq	$0x21, %rax
               	retq

<divv>:
               	leal	0x2(%rdi), %eax
               	movl	%eax, %eax
               	movl	$0xaaaaaaab, %r11d      # imm = 0xAAAAAAAB
               	imulq	%r11, %rax
               	shrq	$0x21, %rax
               	retq

<modv>:
               	leal	0x8(%rdi), %eax
               	movl	%eax, %eax
               	movl	$0xcccccccd, %ecx       # imm = 0xCCCCCCCD
               	imulq	%rax, %rcx
               	shrq	$0x22, %rcx
               	leal	(%rcx,%rcx,4), %ecx
               	subl	%ecx, %eax
               	retq

<less64>:
               	leal	0x2(%rdi), %eax
               	movl	%eax, %eax
               	cmpq	$0x2, %rax
               	setl	%al
               	movzbq	%al, %rax
               	retq

<store8>:
               	leal	0x2(%rdi), %eax
               	movl	%eax, %eax
               	movq	%rax, (%rdx)
               	retq

<pass>:
               	movq	%rdi, %rax
               	retq

<as_arg>:
               	leal	0x2(%rdi), %eax
               	movl	%eax, %edi
               	jmp	<addr>

<index_of>:
               	leal	0x2(%rsi), %eax
               	movl	%eax, %eax
               	movq	(%rdi,%rax,8), %rax
               	retq

<as_double>:
               	leal	0x2(%rdi), %eax
               	movl	%eax, %eax
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rax, %xmm0
               	retq

<usum_nonzero>:
               	leal	(%rdi,%rsi), %eax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	xorl	%eax, %eax
               	retq

<diff_zero>:
               	subl	%esi, %edi
               	movl	$0x7, %eax
               	movl	$0x9, %ecx
               	testl	%edi, %edi
               	cmovneq	%rcx, %rax
               	retq

<main>:
               	subq	$0x38, %rsp
               	movl	$0x7fffffff, 0x10(%rsp) # imm = 0x7FFFFFFF
               	movl	$0x80000000, 0x18(%rsp) # imm = 0x80000000
               	movl	$0xffffffff, 0x20(%rsp) # imm = 0xFFFFFFFF
               	movl	$0x80000000, 0x28(%rsp) # imm = 0x80000000
               	movl	0x18(%rsp), %edi
               	callq	<addr>
               	cmpq	$-0x7fffffff, %rax      # imm = 0x80000001
               	jne	<addr>
               	movl	0x10(%rsp), %edi
               	callq	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xf, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	0x20(%rsp), %eax
               	leal	-0x1(%rax), %edi
               	callq	<addr>
               	movabsq	$0x1fffffffe, %r11      # imm = 0x1FFFFFFFE
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x10, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	0x20(%rsp), %edi
               	movl	$0x2, %esi
               	callq	<addr>
               	cmpq	$0x1, %rax
               	je	<addr>
               	movl	$0x11, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	0x20(%rsp), %edi
               	movl	$0x2, %esi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x12, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	0x20(%rsp), %edi
               	movl	$0x2, %esi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x13, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	0x20(%rsp), %edi
               	movl	$0x2, %esi
               	movl	$0x3, %edx
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x14, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	0x20(%rsp), %edi
               	movl	$0x8, %esi
               	movl	$0x5, %edx
               	callq	<addr>
               	cmpl	$0x2, %eax
               	je	<addr>
               	movl	$0x15, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	0x20(%rsp), %edi
               	movl	$0x2, %esi
               	movl	$0x2, %edx
               	callq	<addr>
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x16, %eax
               	addq	$0x38, %rsp
               	retq
               	movq	$-0x1, 0x8(%rsp)
               	movl	0x20(%rsp), %edi
               	movl	$0x2, %esi
               	leaq	0x8(%rsp), %rdx
               	callq	<addr>
               	movq	0x8(%rsp), %rax
               	cmpq	$0x1, %rax
               	je	<addr>
               	movl	$0x17, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	0x20(%rsp), %edi
               	movl	$0x2, %esi
               	callq	<addr>
               	cmpq	$0x1, %rax
               	je	<addr>
               	movl	$0x18, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	0x20(%rsp), %esi
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x2, %edx
               	callq	<addr>
               	cmpq	$0x16, %rax
               	je	<addr>
               	movl	$0x19, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	0x20(%rsp), %edi
               	movl	$0x2, %esi
               	callq	<addr>
               	ucomisd	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	je	<addr>
               	movl	$0x1a, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	0x28(%rsp), %edi
               	movl	0x28(%rsp), %esi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1d, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	0x28(%rsp), %edi
               	movl	$0x1, %esi
               	callq	<addr>
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x1e, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	0x18(%rsp), %edi
               	movl	0x18(%rsp), %esi
               	callq	<addr>
               	cmpl	$0x7, %eax
               	jne	<addr>
               	movl	0x18(%rsp), %edi
               	xorl	%esi, %esi
               	callq	<addr>
               	cmpl	$0x9, %eax
               	je	<addr>
               	movl	$0x1f, %eax
               	addq	$0x38, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x38, %rsp
               	retq
