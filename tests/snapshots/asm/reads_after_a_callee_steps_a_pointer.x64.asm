
reads_after_a_callee_steps_a_pointer.x64:	file format elf64-x86-64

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

<clear>:
               	xorl	%eax, %eax
               	leaq	-0x20(%rsi), %rcx
               	cmpq	$0x7fffffdf, %rcx       # imm = 0x7FFFFFDF
               	ja	<addr>
               	movq	%rsi, %rax
               	andq	$-0x10, %rax
               	movq	%rax, %rdx
               	shlq	%rdx
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rdi,%rcx), %r8
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rcx
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	vzeroupper
               	andq	$0xf, %rsi
               	movq	%rax, %rcx
               	shlq	%rcx
               	addq	%rdi, %rcx
               	subq	$0x1, %rsi
               	jb	<addr>
               	movw	$0x0, %cs:(%rcx)
               	incq	%rax
               	movq	%rax, %rcx
               	shlq	%rcx
               	addq	%rdi, %rcx
               	subq	$0x1, %rsi
               	jae	<addr>
               	retq

<clear_down>:
               	cmpq	%rsi, %rdi
               	je	<addr>
               	addq	$-0x2, %rdi
               	movw	$0x0, (%rdi)
               	cmpq	%rsi, %rdi
               	jne	<addr>
               	retq

<through>:
               	addq	$0x2, %rdi
               	jmp	<addr>

<count>:
               	movslq	%esi, %rsi
               	shlq	$0x4, %rsi
               	leaq	(%rdi,%rsi), %rax
               	cmpq	%rax, %rdi
               	jae	<addr>
               	addq	%rdx, 0x8(%rdi)
               	addq	$0x10, %rdi
               	cmpq	%rax, %rdi
               	jb	<addr>
               	retq

<behind>:
               	testq	%rsi, %rsi
               	je	<addr>
               	subq	$0x18, %rsp
               	leaq	0x10(%rdi), %rcx
               	leaq	-0x1(%rsi), %rax
               	movq	%rsi, 0x8(%rsp)
               	movq	%rcx, (%rsp)
               	movq	%rcx, %rdi
               	movq	%rax, %rsi
               	callq	<addr>
               	movq	0x8(%rsp), %rsi
               	movq	(%rsp), %rcx
               	movq	%rsi, -0x10(%rcx)
               	addq	$0x18, %rsp
               	retq
               	retq

<one_of_two>:
               	leaq	0x2(%rdi), %rax
               	testl	%esi, %esi
               	cmoveq	%rdi, %rax
               	movw	$0x0, (%rax)
               	retq

<in_turns>:
               	leaq	0x2(%rdi), %rax
               	subq	$0x1, %rsi
               	jb	<addr>
               	movw	$0x0, (%rdi)
               	addq	$0x4, %rdi
               	xchgq	%rdi, %rax
               	subq	$0x1, %rsi
               	jae	<addr>
               	retq

<up>:
               	subq	$0x18, %rsp
               	leaq	(%rsp), %rax
               	movl	$0x80018000, (%rsp)     # imm = 0x80018000
               	movl	$0x80038002, 0x4(%rsp)  # imm = 0x80038002
               	movl	$0x80058004, 0x8(%rsp)  # imm = 0x80058004
               	leaq	0x2(%rax), %rdi
               	movq	<rip>, %rsi # <addr>
               	callq	<addr>
               	cmpw	$0x0, 0x2(%rsp)
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	cmpw	$0x0, 0x4(%rsp)
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	cmpw	$0x0, 0x6(%rsp)
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x18, %rsp
               	retq
               	cmpw	$0x8000, (%rsp)         # imm = 0x8000
               	jne	<addr>
               	cmpw	$0x8004, 0x8(%rsp)      # imm = 0x8004
               	jne	<addr>
               	cmpw	$0x8005, 0xa(%rsp)      # imm = 0x8005
               	jne	<addr>
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x4, %eax
               	jmp	<addr>

<down>:
               	subq	$0x18, %rsp
               	leaq	(%rsp), %rax
               	movl	$0x80018000, (%rsp)     # imm = 0x80018000
               	movl	$0x80038002, 0x4(%rsp)  # imm = 0x80038002
               	movl	$0x80058004, 0x8(%rsp)  # imm = 0x80058004
               	leaq	0xa(%rax), %rdi
               	movq	<rip>, %rax # <addr>
               	shlq	%rax
               	movq	%rdi, %rsi
               	subq	%rax, %rsi
               	callq	<addr>
               	cmpw	$0x0, 0x8(%rsp)
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x18, %rsp
               	retq
               	cmpw	$0x0, 0x6(%rsp)
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x18, %rsp
               	retq
               	cmpw	$0x0, 0x4(%rsp)
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x18, %rsp
               	retq
               	cmpw	$0x8000, (%rsp)         # imm = 0x8000
               	jne	<addr>
               	cmpw	$0x8001, 0x2(%rsp)      # imm = 0x8001
               	jne	<addr>
               	cmpw	$0x8005, 0xa(%rsp)      # imm = 0x8005
               	jne	<addr>
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x8, %eax
               	jmp	<addr>

<chosen>:
               	subq	$0x18, %rsp
               	leaq	0x8(%rsp), %rax
               	leaq	<rip>, %rcx
               	movq	(%rcx), %r10
               	movq	%r10, (%rax)
               	leaq	0x2(%rax), %rdi
               	movq	<rip>, %rsi # <addr>
               	callq	<addr>
               	cmpw	$0x0, 0xc(%rsp)
               	je	<addr>
               	movl	$0x16, %eax
               	addq	$0x18, %rsp
               	retq
               	cmpw	$0x8001, 0xa(%rsp)      # imm = 0x8001
               	je	<addr>
               	movl	$0x17, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rsi # <addr>
               	leaq	0x8(%rsp), %rdi
               	callq	<addr>
               	cmpw	$0x0, 0x8(%rsp)
               	je	<addr>
               	movl	$0x18, %eax
               	addq	$0x18, %rsp
               	retq
               	cmpw	$0x0, 0xa(%rsp)
               	je	<addr>
               	movl	$0x19, %eax
               	addq	$0x18, %rsp
               	retq
               	cmpw	$0x0, 0xc(%rsp)
               	jne	<addr>
               	cmpw	$0x8003, 0xe(%rsp)      # imm = 0x8003
               	jne	<addr>
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x1a, %eax
               	jmp	<addr>

<global>:
               	pushq	%rax
               	movl	$0x80018000, <rip> # imm = 0x80018000
                                                # <addr>
               	movl	$0x80038002, <rip> # imm = 0x80038002
                                                # <addr>
               	movl	$0x80058004, <rip> # imm = 0x80058004
                                                # <addr>
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpw	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x9, %eax
               	popq	%r11
               	retq
               	cmpw	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0xa, %eax
               	popq	%r11
               	retq
               	cmpw	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0xb, %eax
               	popq	%r11
               	retq
               	cmpw	$0x8000, <rip> # imm = 0x8000
                                                # <addr>
               	jne	<addr>
               	cmpw	$0x8004, <rip> # imm = 0x8004
                                                # <addr>
               	jne	<addr>
               	xorl	%eax, %eax
               	popq	%r11
               	retq
               	movl	$0xc, %eax
               	jmp	<addr>

<records>:
               	subq	$0x48, %rsp
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rdi)
               	movups	0x20(%rax), %xmm14
               	movups	%xmm14, 0x20(%rdi)
               	movups	0x30(%rax), %xmm14
               	movups	%xmm14, 0x30(%rdi)
               	movq	<rip>, %rsi # <addr>
               	movl	$0x5, %edx
               	callq	<addr>
               	cmpq	$0xf, 0x8(%rsp)
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0x48, %rsp
               	retq
               	cmpq	$0x19, 0x18(%rsp)
               	je	<addr>
               	movl	$0xe, %eax
               	addq	$0x48, %rsp
               	retq
               	cmpq	$0x23, 0x28(%rsp)
               	je	<addr>
               	movl	$0xf, %eax
               	addq	$0x48, %rsp
               	retq
               	cmpq	$0x28, 0x38(%rsp)
               	jne	<addr>
               	cmpq	$0x2, 0x10(%rsp)
               	je	<addr>
               	movl	$0x10, %eax
               	addq	$0x48, %rsp
               	retq
               	movq	<rip>, %rsi # <addr>
               	leaq	(%rsp), %rdi
               	callq	<addr>
               	cmpq	$0x3, (%rsp)
               	je	<addr>
               	movl	$0x11, %eax
               	addq	$0x48, %rsp
               	retq
               	cmpq	$0x2, 0x10(%rsp)
               	je	<addr>
               	movl	$0x12, %eax
               	addq	$0x48, %rsp
               	retq
               	cmpq	$0x1, 0x20(%rsp)
               	je	<addr>
               	movl	$0x13, %eax
               	addq	$0x48, %rsp
               	retq
               	xorl	%eax, %eax
               	movl	$0x14, %ecx
               	cmpq	$0x4, 0x30(%rsp)
               	cmovneq	%rcx, %rax
               	addq	$0x48, %rsp
               	retq

<in_a_loop>:
               	subq	$0x38, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	leaq	0x10(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rcx), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	movups	0x20(%rcx), %xmm14
               	movups	%xmm14, 0x20(%rax)
               	xorl	%ebp, %ebp
               	movl	$0x1, %ebx
               	movq	<rip>, %rsi # <addr>
               	movq	%rbx, %rdx
               	leaq	0x10(%rsp), %rdi
               	callq	<addr>
               	addq	0x38(%rsp), %rbp
               	incq	%rbx
               	cmpl	$0x4, %ebx
               	jle	<addr>
               	xorl	%eax, %eax
               	movl	$0x15, %ecx
               	cmpq	$0x14, %rbp
               	cmovneq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x38, %rsp
               	retq

<main>:
               	subq	$0x40, %rsp
               	pushq	%rbx
               	leaq	-<rip>, %rax # <addr>
               	movq	%rax, 0x10(%rsp)
               	leaq	-<rip>, %rax # <addr>
               	movq	%rax, 0x18(%rsp)
               	leaq	-<rip>, %rax # <addr>
               	movq	%rax, 0x20(%rsp)
               	leaq	-<rip>, %rax # <addr>
               	movq	%rax, 0x28(%rsp)
               	leaq	-<rip>, %rax # <addr>
               	movq	%rax, 0x30(%rsp)
               	leaq	-<rip>, %rax # <addr>
               	movq	%rax, 0x38(%rsp)
               	xorl	%ebx, %ebx
               	leaq	0x10(%rsp), %rax
               	movq	%rbx, %rcx
               	shlq	$0x3, %rcx
               	addq	%rcx, %rax
               	movq	(%rax), %rax
               	callq	*%rax
               	testl	%eax, %eax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0x6, %ebx
               	jb	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	addq	$0x40, %rsp
               	retq
               	popq	%rbx
               	addq	$0x40, %rsp
               	retq
