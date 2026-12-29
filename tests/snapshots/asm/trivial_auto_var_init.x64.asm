
trivial_auto_var_init.x64:	file format elf64-x86-64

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

<dirty>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	leaq	-0x2000(%rbp), %rcx
               	leaq	0x2000(%rcx), %rdx
               	movq	%rcx, %rax
               	cmpq	%rdx, %rax
               	jae	<addr>
               	movq	$0x0, (%rax)
               	addq	$0x8, %rax
               	cmpq	%rdx, %rax
               	jb	<addr>
               	xorl	%eax, %eax
               	leaq	(%rcx,%rax), %rdx
               	movb	$-0x56, (%rdx)
               	incq	%rax
               	cmpl	$0x2000, %eax           # imm = 0x2000
               	jb	<addr>
               	leave
               	retq

<mismatches>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	cmpq	%rsi, %rcx
               	jae	<addr>
               	leaq	%cs:(%rdi,%rcx), %rdx
               	movzbq	(%rdx), %rdx
               	leaq	0x1(%rax), %r8
               	testl	%edx, %edx
               	cmovneq	%r8, %rax
               	incq	%rcx
               	cmpq	%rsi, %rcx
               	jb	<addr>
               	retq

<scalar_long_double>:
               	subq	$0x18, %rsp
               	leaq	(%rsp), %rdi
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rdi)
               	movl	$0x10, %esi
               	callq	<addr>
               	addq	$0x18, %rsp
               	retq

<scalar_int128>:
               	subq	$0x18, %rsp
               	leaq	(%rsp), %rdi
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rdi)
               	movl	$0x10, %esi
               	callq	<addr>
               	addq	$0x18, %rsp
               	retq

<array_bytes>:
               	subq	$0x28, %rsp
               	leaq	(%rsp), %rdi
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rdi)
               	movups	%xmm14, 0x10(%rdi)
               	movl	$0x20, %esi
               	callq	<addr>
               	addq	$0x28, %rsp
               	retq

<struct_bytes>:
               	subq	$0x20, %rsp
               	pushq	%rbx
               	leaq	0x10(%rsp), %rdi
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rdi)
               	movl	$0x1, %esi
               	callq	<addr>
               	movq	%rax, %rbx
               	leaq	0x10(%rsp), %rax
               	leaq	0x4(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	addl	%eax, %ebx
               	leaq	0x10(%rsp), %rax
               	leaq	0x8(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	addl	%ebx, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq

<union_bytes>:
               	subq	$0x18, %rsp
               	leaq	0x8(%rsp), %rdi
               	movq	$0x0, (%rdi)
               	movl	$0x8, %esi
               	callq	<addr>
               	addq	$0x18, %rsp
               	retq

<big_array>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	leaq	-0x1000(%rbp), %rdi
               	xorps	%xmm14, %xmm14
               	movq	%rdi, %r10
               	leaq	0x1000(%r10), %r11
               	movups	%xmm14, (%r10)
               	addq	$0x10, %r10
               	cmpq	%r11, %r10
               	jb	<addr>
               	movl	$0x1000, %esi           # imm = 0x1000
               	callq	<addr>
               	leave
               	retq

<vla_bytes>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	movl	$0x128, %r9d            # imm = 0x128
               	movq	%r9, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rdx
               	subq	%r11, %rdx
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rdx, %rsp
               	leaq	0x128(%rdx), %rsi
               	xorl	%eax, %eax
               	movq	%rsi, %rcx
               	subq	%rdx, %rcx
               	xorl	%edi, %edi
               	cmpq	%rsi, %rdx
               	cmovaq	%rdi, %rcx
               	shrq	$0x3, %rcx
               	cmpq	$0x8, %rcx
               	jb	<addr>
               	movq	%rcx, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %rdi
               	shlq	$0x3, %rdi
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rdx,%rcx), %r8
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rcx
               	cmpq	%rdi, %rcx
               	jne	<addr>
               	vzeroupper
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	addq	%rdx, %rcx
               	cmpq	%rsi, %rcx
               	jae	<addr>
               	movq	$0x0, (%rcx)
               	incq	%rax
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	addq	%rdx, %rcx
               	cmpq	%rsi, %rcx
               	jb	<addr>
               	movq	%rdx, %rdi
               	movq	%r9, %rsi
               	callq	<addr>
               	leave
               	retq

<vla_odd>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	movl	$0x5, %r9d
               	movq	%r9, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rdx
               	subq	%r11, %rdx
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rdx, %rsp
               	leaq	0x8(%rdx), %rsi
               	xorl	%eax, %eax
               	movq	%rsi, %rcx
               	subq	%rdx, %rcx
               	xorl	%edi, %edi
               	cmpq	%rsi, %rdx
               	cmovaq	%rdi, %rcx
               	shrq	$0x3, %rcx
               	cmpq	$0x8, %rcx
               	jb	<addr>
               	movq	%rcx, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %rdi
               	shlq	$0x3, %rdi
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rdx,%rcx), %r8
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rcx
               	cmpq	%rdi, %rcx
               	jne	<addr>
               	vzeroupper
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	addq	%rdx, %rcx
               	cmpq	%rsi, %rcx
               	jae	<addr>
               	movq	$0x0, (%rcx)
               	incq	%rax
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	addq	%rdx, %rcx
               	cmpq	%rsi, %rcx
               	jb	<addr>
               	movq	%rdx, %rdi
               	movq	%r9, %rsi
               	callq	<addr>
               	leave
               	retq

<main>:
               	pushq	%rbx
               	callq	<addr>
               	callq	<addr>
               	callq	<addr>
               	callq	<addr>
               	callq	<addr>
               	callq	<addr>
               	callq	<addr>
               	callq	<addr>
               	callq	<addr>
               	movq	%rax, %rbx
               	callq	<addr>
               	callq	<addr>
               	addq	%rax, %rbx
               	callq	<addr>
               	callq	<addr>
               	callq	<addr>
               	addq	%rax, %rbx
               	callq	<addr>
               	callq	<addr>
               	addq	%rax, %rbx
               	callq	<addr>
               	callq	<addr>
               	addq	%rax, %rbx
               	callq	<addr>
               	callq	<addr>
               	addq	%rax, %rbx
               	callq	<addr>
               	movl	$0x25, %edi
               	callq	<addr>
               	addq	%rax, %rbx
               	callq	<addr>
               	movl	$0x5, %edi
               	callq	<addr>
               	addq	%rax, %rbx
               	callq	<addr>
               	callq	<addr>
               	callq	<addr>
               	callq	<addr>
               	movl	$0x64, %eax
               	cmpl	$0x64, %ebx
               	cmovleq	%rbx, %rax
               	popq	%rbx
               	retq
