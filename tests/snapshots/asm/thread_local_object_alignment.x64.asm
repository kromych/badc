
thread_local_object_alignment.x64:	file format elf64-x86-64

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

<file_scope_boundaries>:
               	movq	%fs:0x0, %rdx
               	addq	$-0xf8, %rdx
               	testb	$0x7, %dl
               	je	<addr>
               	movl	$0xb, %eax
               	retq
               	movq	%fs:0x0, %rcx
               	addq	$-0xe0, %rcx
               	testb	$0xf, %cl
               	je	<addr>
               	movl	$0xc, %eax
               	retq
               	movq	%fs:0x0, %rax
               	addq	$-0xc0, %rax
               	testb	$0xf, %al
               	je	<addr>
               	movl	$0xd, %eax
               	retq
               	leal	0x10(%rax), %esi
               	testb	$0xf, %sil
               	je	<addr>
               	movl	$0xe, %eax
               	retq
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, (%rdx)
               	movq	$0x1, (%rcx)
               	movq	$0x2, 0x8(%rcx)
               	movq	$0x3, 0x10(%rax)
               	movq	$0x4, 0x18(%rax)
               	movq	%fs:0x0, %rsi
               	addq	$-0x100, %rsi
               	movb	$0x1, (%rsi)
               	movq	%fs:0x0, %rdi
               	addq	$-0xf0, %rdi
               	movb	$0x2, (%rdi)
               	movq	%fs:0x0, %r8
               	addq	$-0xd0, %r8
               	movb	$0x3, (%r8)
               	movsd	(%rdx), %xmm1
               	ucomisd	%xmm0, %xmm1
               	jp	<addr>
               	je	<addr>
               	movl	$0xf, %eax
               	retq
               	movq	(%rcx), %rdx
               	movq	0x8(%rcx), %rcx
               	addq	%rdx, %rcx
               	addq	0x10(%rax), %rcx
               	movq	0x18(%rax), %rax
               	addq	%rcx, %rax
               	cmpq	$0xa, %rax
               	je	<addr>
               	movl	$0x10, %eax
               	retq
               	movsbq	(%rsi), %rax
               	movsbq	(%rdi), %rcx
               	addl	%ecx, %eax
               	addl	$0x3, %eax
               	cmpl	$0x6, %eax
               	je	<addr>
               	movl	$0x11, %eax
               	retq
               	xorl	%eax, %eax
               	retq

<block_scope_boundaries>:
               	movq	%fs:0x0, %rcx
               	addq	$-0x98, %rcx
               	testb	$0x7, %cl
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	movq	%fs:0x0, %rax
               	addq	$-0x80, %rax
               	testb	$0xf, %al
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	movq	%fs:0x0, %rsi
               	addq	$-0x68, %rsi
               	testb	$0x7, %sil
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	movq	%fs:0x0, %rdx
               	addq	$-0x50, %rdx
               	testb	$0xf, %dl
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, (%rcx)
               	movq	$0x3, (%rax)
               	movq	$0x4, 0x8(%rax)
               	movl	$0x5, %eax
               	movq	%rax, (%rsi)
               	movq	$0x6, (%rdx)
               	movl	$0x7, %r8d
               	movq	%r8, 0x8(%rdx)
               	movq	%fs:0x0, %rdx
               	addq	$-0xa0, %rdx
               	movb	$0x1, (%rdx)
               	movq	%fs:0x0, %rsi
               	addq	$-0x90, %rsi
               	movb	$0x2, (%rsi)
               	movq	%fs:0x0, %rdi
               	addq	$-0x70, %rdi
               	movb	$0x3, (%rdi)
               	movq	%fs:0x0, %r9
               	addq	$-0x60, %r9
               	movb	$0x4, (%r9)
               	movsd	(%rcx), %xmm1
               	ucomisd	%xmm0, %xmm1
               	jp	<addr>
               	jne	<addr>
               	movq	%fs:0x0, %rcx
               	addq	$-0x68, %rcx
               	cmpq	$0x5, (%rcx)
               	je	<addr>
               	retq
               	movq	%fs:0x0, %rax
               	addq	$-0x80, %rax
               	movq	(%rax), %rcx
               	addq	0x8(%rax), %rcx
               	movq	%fs:0x0, %rax
               	addq	$-0x50, %rax
               	addq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	addq	%rcx, %rax
               	cmpq	$0x14, %rax
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	movsbq	(%rdx), %rax
               	movsbq	(%rsi), %rcx
               	addl	%ecx, %eax
               	movsbq	(%rdi), %rcx
               	addl	%ecx, %eax
               	addl	$0x4, %eax
               	cmpl	$0xa, %eax
               	je	<addr>
               	movq	%r8, %rax
               	retq
               	xorl	%eax, %eax
               	retq

<wide_array_boundary>:
               	movq	%fs:0x0, %rax
               	addq	$-0x30, %rax
               	testb	$0xf, %al
               	je	<addr>
               	movl	$0x8, %eax
               	retq
               	leal	0x10(%rax), %ecx
               	testb	$0xf, %cl
               	je	<addr>
               	movl	$0x9, %eax
               	retq
               	movq	$0x8, 0x20(%rax)
               	movq	%fs:0x0, %rcx
               	addq	$-0x40, %rcx
               	movb	$0x1, (%rcx)
               	movq	0x20(%rax), %rax
               	incq	%rax
               	cmpq	$0x9, %rax
               	je	<addr>
               	movl	$0xa, %eax
               	retq
               	xorl	%eax, %eax
               	retq

<main>:
               	pushq	%rax
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	popq	%r11
               	retq
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	popq	%r11
               	retq
               	popq	%r11
               	jmp	<addr>
