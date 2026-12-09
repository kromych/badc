
mul_add_contraction.x64:	file format elf64-x86-64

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
               	xorl	%eax, %eax
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x18, %rax, %r8
               	leaq	(%rsi,%r8), %rdi
               	movl	(%rdi), %ecx
               	movl	0x4(%rdi), %r9d
               	movl	0x8(%rdi), %edx
               	movl	%ecx, %r10d
               	imull	%r9d, %r10d
               	leal	(%rdx,%r10), %r11d
               	cmpl	0xc(%rdi), %r11d
               	jne	<addr>
               	leaq	(%rsi,%r8), %rdi
               	cmpl	0xc(%rdi), %r11d
               	jne	<addr>
               	movl	%edx, %r8d
               	subl	%r10d, %r8d
               	imulq	$0x18, %rax, %rdi
               	leaq	(%rsi,%rdi), %r10
               	cmpl	0x10(%r10), %r8d
               	jne	<addr>
               	imull	%r9d, %ecx
               	movl	%ecx, %r8d
               	subl	%edx, %r8d
               	addq	%rsi, %rdi
               	cmpl	0x14(%rdi), %r8d
               	jne	<addr>
               	subl	%ecx, %edx
               	movl	%edx, %r8d
               	xorl	%ecx, %r8d
               	movl	0x10(%rdi), %edi
               	xorl	%ecx, %edi
               	nopl	(%rax)
               	cmpl	%edi, %r8d
               	jne	<addr>
               	imulq	$0x18, %rax, %rcx
               	addq	%rsi, %rcx
               	cmpl	0x10(%rcx), %edx
               	jne	<addr>
               	incq	%rax
               	nopl	(%rax)
               	cmpl	$0x7, %eax
               	jb	<addr>
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movl	(%rdx,%rax,4), %esi
               	leal	(%rsi,%rsi,2), %esi
               	addl	%esi, %ecx
               	incq	%rax
               	cmpl	$0x5, %eax
               	jl	<addr>
               	cmpl	$0x33, %ecx
               	je	<addr>
               	movl	$0x46, %eax
               	retq
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	subl	(%rdx,%rax,4), %ecx
               	incq	%rax
               	cmpl	$0x5, %eax
               	jl	<addr>
               	cmpl	$-0x11, %ecx
               	je	<addr>
               	movl	$0x48, %eax
               	retq
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	imull	$0x7, (%rdx,%rax,4), %esi
               	addl	%esi, %ecx
               	incq	%rax
               	cmpl	$0x3, %eax
               	jl	<addr>
               	cmpl	$0x2a, %ecx
               	je	<addr>
               	movl	$0x49, %eax
               	retq
               	xorl	%eax, %eax
               	retq
               	movl	$0xf, %eax
               	retq
               	movl	$0xe, %eax
               	retq
               	movl	$0xd, %eax
               	retq
               	movl	$0xc, %eax
               	retq
               	movl	$0xb, %eax
               	retq
               	movl	$0xa, %eax
               	retq
