
vectorized_loop_reads_frame_arrays.x64:	file format elf64-x86-64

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

<sum>:
               	subq	$0x328, %rsp            # imm = 0x328
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	leaq	0x8(%rsp), %r8
               	movq	%rcx, %rdx
               	shlq	$0x3, %rdx
               	addq	%rdx, %r8
               	addq	%rsi, %rdx
               	movq	(%rdx), %rdx
               	movq	%rdx, (%r8)
               	leaq	0x1(%rcx), %rdx
               	movq	%rdx, %r9
               	shlq	$0x3, %r9
               	addq	%rsi, %r9
               	movq	(%r9), %r9
               	movq	%r9, 0x110(%rsp,%rcx,8)
               	movq	%rdx, %rcx
               	cmpl	$0x21, %ecx
               	jl	<addr>
               	leaq	0x218(%rsp), %r8
               	leaq	0x8(%rsp), %r9
               	leaq	0x110(%rsp), %r10
               	xorl	%ecx, %ecx
               	movl	$0x21, %edx
               	cmpq	$0x8, %rdx
               	jl	<addr>
               	movq	%rdx, %rcx
               	andq	$-0x4, %rcx
               	movq	%rcx, %rsi
               	shlq	$0x3, %rsi
               	xorl	%edx, %edx
               	vmovq	%rdi, %xmm1
               	vpbroadcastq	%xmm1, %ymm1
               	leaq	(%r9,%rdx), %r11
               	vmovups	(%r11), %ymm0
               	vpxor	(%r10,%rdx), %ymm0, %ymm2
               	vpand	%ymm2, %ymm1, %ymm2
               	vpxor	%ymm2, %ymm0, %ymm0
               	leaq	(%r8,%rdx), %r11
               	vmovups	%ymm0, (%r11)
               	addq	$0x20, %rdx
               	cmpq	%rsi, %rdx
               	jne	<addr>
               	vzeroupper
               	cmpl	$0x21, %ecx
               	jge	<addr>
               	movq	0x8(%rsp,%rcx,8), %rsi
               	movq	%rsi, %rdx
               	xorq	0x110(%rsp,%rcx,8), %rdx
               	andq	%rdi, %rdx
               	xorq	%rdx, %rsi
               	movq	%rsi, 0x218(%rsp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x21, %ecx
               	jl	<addr>
               	xorl	%ecx, %ecx
               	leaq	(%rax,%rax,2), %rax
               	addq	0x218(%rsp,%rcx,8), %rax
               	incq	%rcx
               	cmpl	$0x21, %ecx
               	jl	<addr>
               	addq	$0x328, %rsp            # imm = 0x328
               	retq

<main>:
               	pushq	%rax
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%ebx, %ebx
               	leaq	<rip>, %rcx # <addr>
               	movq	%rbx, %rax
               	imulq	$0x7, %rax, %rdx
               	incq	%rdx
               	movq	%rdx, (%rcx,%rax,8)
               	incq	%rax
               	cmpl	$0x22, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rbx, %rbp
               	leaq	(%rbp,%rbp,2), %rdx
               	movq	%rdx, %rbp
               	addq	(%rcx,%rax,8), %rbp
               	leaq	(%rbx,%rbx,2), %rdx
               	leaq	0x1(%rax), %rsi
               	movq	%rdx, %rbx
               	addq	0x8(%rcx,%rax,8), %rbx
               	movq	%rsi, %rax
               	cmpl	$0x21, %eax
               	jl	<addr>
               	xorl	%edi, %edi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	cmpq	%rbp, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	$-0x1, %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	cmpq	%rbx, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
