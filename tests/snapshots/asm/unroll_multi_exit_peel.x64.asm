
unroll_multi_exit_peel.x64:	file format elf64-x86-64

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

<scan_peeled>:
               	xorl	%ecx, %ecx
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jge	<addr>
               	movq	%rcx, %rax
               	negq	%rax
               	subq	%rcx, %rax
               	decq	%rax
               	retq
               	movq	<rip>, %rax # <addr>
               	imulq	%rdx, %rax
               	movq	<rip>, %rdx # <addr>
               	cmpq	%rdi, %rdx
               	jge	<addr>
               	shlq	$0x3, %rax
               	addq	%rcx, %rax
               	retq
               	movl	$0x1, %ecx
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	movq	<rip>, %rsi # <addr>
               	imulq	%rdx, %rsi
               	addq	%rsi, %rax
               	movq	<rip>, %rdx # <addr>
               	cmpq	%rdi, %rdx
               	jl	<addr>
               	movl	$0x2, %ecx
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	movq	<rip>, %rsi # <addr>
               	imulq	%rsi, %rdx
               	addq	%rdx, %rax
               	movq	<rip>, %rdx # <addr>
               	cmpq	%rdi, %rdx
               	jl	<addr>
               	movl	$0x3, %ecx
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	movq	<rip>, %rsi # <addr>
               	imulq	%rdx, %rsi
               	addq	%rsi, %rax
               	movq	<rip>, %rdx # <addr>
               	cmpq	%rdi, %rdx
               	jl	<addr>
               	movl	$0x4, %ecx
               	jmp	<addr>

<main>:
               	subq	$0x18, %rsp
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	movq	<rip>, %rcx # <addr>
               	imulq	%rcx, %rax
               	shlq	%rax
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %rdx # <addr>
               	imulq	%rdx, %rcx
               	shlq	%rcx
               	leaq	(%rax,%rcx), %rdx
               	movl	$0x2, %ecx
               	movq	<rip>, %rax # <addr>
               	movq	<rip>, %rsi # <addr>
               	imulq	%rsi, %rax
               	shlq	%rax
               	addq	%rdx, %rax
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jge	<addr>
               	shlq	$0x3, %rax
               	addq	%rcx, %rax
               	cmpq	$0x10e14, %rax          # imm = 0x10E14
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	$-0x2, %rdi
               	callq	<addr>
               	cmpq	$0x870c, %rax           # imm = 0x870C
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %rdx # <addr>
               	imulq	%rdx, %rcx
               	movq	<rip>, %rdx # <addr>
               	movq	<rip>, %rsi # <addr>
               	imulq	%rsi, %rdx
               	leaq	(%rcx,%rdx), %rsi
               	movl	$0x2, %edx
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %rdi # <addr>
               	imulq	%rdi, %rcx
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jge	<addr>
               	shlq	$0x3, %rcx
               	leaq	(%rcx,%rdx), %r8
               	movl	<rip>, %esi # <addr>
               	movq	%rax, %rcx
               	cmpl	%esi, %eax
               	jge	<addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx,%rax,8), %rdx
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rax,8), %rdi
               	imulq	%rdi, %rdx
               	addq	%rdx, %rcx
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx,%rax,8), %rdx
               	testq	%rdx, %rdx
               	jl	<addr>
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	shlq	$0x3, %rcx
               	addq	%rcx, %rax
               	cmpq	%rax, %r8
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %rdx # <addr>
               	imulq	%rdx, %rcx
               	movq	<rip>, %rdx # <addr>
               	movq	<rip>, %rsi # <addr>
               	imulq	%rsi, %rdx
               	leaq	(%rcx,%rdx), %rsi
               	movl	$0x2, %edx
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %rdi # <addr>
               	imulq	%rdi, %rcx
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jge	<addr>
               	shlq	$0x3, %rcx
               	leaq	(%rcx,%rdx), %r8
               	movl	<rip>, %esi # <addr>
               	movq	%rax, %rcx
               	cmpl	%esi, %eax
               	jge	<addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx,%rax,8), %rdx
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rax,8), %rdi
               	imulq	%rdi, %rdx
               	addq	%rdx, %rcx
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx,%rax,8), %rdx
               	testq	%rdx, %rdx
               	jl	<addr>
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	shlq	$0x3, %rcx
               	addq	%rcx, %rax
               	cmpq	%rax, %r8
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %rdx # <addr>
               	imulq	%rdx, %rcx
               	movq	<rip>, %rdx # <addr>
               	movq	<rip>, %rsi # <addr>
               	imulq	%rsi, %rdx
               	leaq	(%rcx,%rdx), %rsi
               	movl	$0x2, %edx
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %rdi # <addr>
               	imulq	%rdi, %rcx
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jge	<addr>
               	shlq	$0x3, %rcx
               	leaq	(%rcx,%rdx), %r8
               	movl	<rip>, %esi # <addr>
               	movq	%rax, %rcx
               	cmpl	%esi, %eax
               	jge	<addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx,%rax,8), %rdx
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rax,8), %rdi
               	imulq	%rdi, %rdx
               	addq	%rdx, %rcx
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx,%rax,8), %rdx
               	nopl	(%rax)
               	testq	%rdx, %rdx
               	jl	<addr>
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	shlq	$0x3, %rcx
               	addq	%rcx, %rax
               	cmpq	%rax, %r8
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %rdx # <addr>
               	imulq	%rdx, %rcx
               	shlq	%rcx
               	movq	<rip>, %rdx # <addr>
               	movq	<rip>, %rsi # <addr>
               	imulq	%rsi, %rdx
               	shlq	%rdx
               	leaq	(%rcx,%rdx), %rsi
               	movl	$0x2, %edx
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %rdi # <addr>
               	imulq	%rdi, %rcx
               	shlq	%rcx
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jge	<addr>
               	shlq	$0x3, %rcx
               	leaq	(%rcx,%rdx), %r8
               	movl	<rip>, %esi # <addr>
               	movq	%rax, %rcx
               	cmpl	%esi, %eax
               	jge	<addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx,%rax,8), %rdx
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rax,8), %rdi
               	imulq	%rdi, %rdx
               	shlq	%rdx
               	addq	%rdx, %rcx
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx,%rax,8), %rdx
               	testq	%rdx, %rdx
               	jl	<addr>
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	shlq	$0x3, %rcx
               	addq	%rcx, %rax
               	cmpq	%rax, %r8
               	jne	<addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %rdx # <addr>
               	imulq	%rdx, %rcx
               	shlq	%rcx
               	movq	<rip>, %rdx # <addr>
               	movq	<rip>, %rsi # <addr>
               	imulq	%rsi, %rdx
               	shlq	%rdx
               	leaq	(%rcx,%rdx), %rsi
               	movl	$0x2, %edx
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %rdi # <addr>
               	imulq	%rdi, %rcx
               	shlq	%rcx
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jge	<addr>
               	shlq	$0x3, %rcx
               	leaq	(%rcx,%rdx), %r8
               	movl	<rip>, %esi # <addr>
               	movq	%rax, %rcx
               	cmpl	%esi, %eax
               	jge	<addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx,%rax,8), %rdx
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rax,8), %rdi
               	imulq	%rdi, %rdx
               	shlq	%rdx
               	addq	%rdx, %rcx
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx,%rax,8), %rdx
               	testq	%rdx, %rdx
               	jl	<addr>
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	shlq	$0x3, %rcx
               	addq	%rcx, %rax
               	cmpq	%rax, %r8
               	jne	<addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %rdx # <addr>
               	imulq	%rdx, %rcx
               	shlq	%rcx
               	movq	<rip>, %rdx # <addr>
               	movq	<rip>, %rsi # <addr>
               	imulq	%rsi, %rdx
               	shlq	%rdx
               	leaq	(%rcx,%rdx), %rsi
               	movl	$0x2, %edx
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %rdi # <addr>
               	imulq	%rdi, %rcx
               	shlq	%rcx
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jge	<addr>
               	shlq	$0x3, %rcx
               	leaq	(%rcx,%rdx), %r8
               	movl	<rip>, %esi # <addr>
               	movq	%rax, %rcx
               	cmpl	%esi, %eax
               	jge	<addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx,%rax,8), %rdx
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rax,8), %rdi
               	imulq	%rdi, %rdx
               	shlq	%rdx
               	addq	%rdx, %rcx
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx,%rax,8), %rdx
               	nopl	(%rax)
               	testq	%rdx, %rdx
               	jl	<addr>
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	shlq	$0x3, %rcx
               	addq	%rcx, %rax
               	cmpq	%rax, %r8
               	jne	<addr>
               	movl	$0x3, %eax
               	movl	$0x1, %ecx
               	movq	%rcx, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, <rip> # <addr>
               	xorl	%edx, %edx
               	movq	<rip>, %rsi # <addr>
               	movq	<rip>, %rdi # <addr>
               	imulq	%rdi, %rsi
               	imulq	%rax, %rsi
               	movq	<rip>, %rdi # <addr>
               	movq	<rip>, %r8 # <addr>
               	imulq	%r8, %rdi
               	imulq	%rax, %rdi
               	addq	%rdi, %rsi
               	movq	<rip>, %rdi # <addr>
               	testq	%rdi, %rdi
               	jge	<addr>
               	shlq	$0x3, %rsi
               	leaq	(%rsi,%rcx), %r9
               	movl	<rip>, %edi # <addr>
               	movq	%rdx, %rcx
               	cmpl	%edi, %edx
               	jge	<addr>
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rdx,8), %rsi
               	leaq	<rip>, %r8 # <addr>
               	movq	(%r8,%rdx,8), %r8
               	imulq	%r8, %rsi
               	imulq	%rax, %rsi
               	addq	%rsi, %rcx
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rdx,8), %rsi
               	testq	%rsi, %rsi
               	jl	<addr>
               	incq	%rdx
               	nopl	(%rax,%rax)
               	cmpl	%edi, %edx
               	jl	<addr>
               	shlq	$0x3, %rcx
               	addq	%rdx, %rcx
               	cmpq	%rcx, %r9
               	jne	<addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movq	<rip>, %rdx # <addr>
               	movq	<rip>, %rsi # <addr>
               	imulq	%rsi, %rdx
               	imulq	%rax, %rdx
               	movq	<rip>, %rsi # <addr>
               	movq	<rip>, %rdi # <addr>
               	imulq	%rdi, %rsi
               	imulq	%rax, %rsi
               	leaq	(%rdx,%rsi), %rdi
               	movl	$0x2, %esi
               	movq	<rip>, %rdx # <addr>
               	movq	<rip>, %r8 # <addr>
               	imulq	%r8, %rdx
               	imulq	%rax, %rdx
               	addq	%rdi, %rdx
               	movq	<rip>, %rdi # <addr>
               	testq	%rdi, %rdi
               	jge	<addr>
               	shlq	$0x3, %rdx
               	leaq	(%rdx,%rsi), %r9
               	movl	<rip>, %edi # <addr>
               	movq	%rcx, %rdx
               	cmpl	%edi, %ecx
               	jge	<addr>
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rcx,8), %rsi
               	leaq	<rip>, %r8 # <addr>
               	movq	(%r8,%rcx,8), %r8
               	imulq	%r8, %rsi
               	imulq	%rax, %rsi
               	addq	%rsi, %rdx
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rcx,8), %rsi
               	nopl	(%rax)
               	testq	%rsi, %rsi
               	jl	<addr>
               	incq	%rcx
               	cmpl	%edi, %ecx
               	jl	<addr>
               	shlq	$0x3, %rdx
               	addq	%rdx, %rcx
               	cmpq	%rcx, %r9
               	jne	<addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movq	<rip>, %rdx # <addr>
               	movq	<rip>, %rsi # <addr>
               	imulq	%rsi, %rdx
               	imulq	%rax, %rdx
               	movq	<rip>, %rsi # <addr>
               	movq	<rip>, %rdi # <addr>
               	imulq	%rdi, %rsi
               	imulq	%rax, %rsi
               	leaq	(%rdx,%rsi), %rdi
               	movl	$0x2, %esi
               	movq	<rip>, %rdx # <addr>
               	movq	<rip>, %r8 # <addr>
               	imulq	%r8, %rdx
               	imulq	%rax, %rdx
               	addq	%rdi, %rdx
               	movq	<rip>, %rdi # <addr>
               	testq	%rdi, %rdi
               	jge	<addr>
               	shlq	$0x3, %rdx
               	leaq	(%rdx,%rsi), %r9
               	movl	<rip>, %edi # <addr>
               	movq	%rcx, %rdx
               	cmpl	%edi, %ecx
               	jge	<addr>
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rcx,8), %rsi
               	leaq	<rip>, %r8 # <addr>
               	movq	(%r8,%rcx,8), %r8
               	imulq	%r8, %rsi
               	imulq	%rax, %rsi
               	addq	%rsi, %rdx
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rcx,8), %rsi
               	testq	%rsi, %rsi
               	jl	<addr>
               	incq	%rcx
               	cmpl	%edi, %ecx
               	jl	<addr>
               	shlq	$0x3, %rdx
               	leaq	(%rdx,%rcx), %rax
               	cmpq	%rax, %r9
               	jne	<addr>
               	movq	$-0x2, %rdx
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	%rdx, 0x8(%rsp)
               	movq	%rdx, %rdi
               	callq	<addr>
               	movq	0x8(%rsp), %rdx
               	movl	<rip>, %r9d # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rsi
               	cmpl	%r9d, %ecx
               	jge	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rcx,8), %rdi
               	nopw	(%rax,%rax)
               	testq	%rdi, %rdi
               	jl	<addr>
               	leaq	<rip>, %r8 # <addr>
               	movq	(%r8,%rcx,8), %r8
               	imulq	%rdi, %r8
               	addq	%r8, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rcx,8), %rdi
               	cmpq	%rdx, %rdi
               	jl	<addr>
               	incq	%rcx
               	cmpl	%r9d, %ecx
               	jl	<addr>
               	shlq	$0x3, %rsi
               	addq	%rsi, %rcx
               	nopw	(%rax,%rax)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	%rdx, 0x8(%rsp)
               	movq	%rdx, %rdi
               	callq	<addr>
               	movq	0x8(%rsp), %rdx
               	movl	<rip>, %r9d # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rsi
               	cmpl	%r9d, %ecx
               	jge	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rcx,8), %rdi
               	nopl	(%rax,%rax)
               	testq	%rdi, %rdi
               	jl	<addr>
               	leaq	<rip>, %r8 # <addr>
               	movq	(%r8,%rcx,8), %r8
               	imulq	%rdi, %r8
               	addq	%r8, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rcx,8), %rdi
               	cmpq	%rdx, %rdi
               	jl	<addr>
               	incq	%rcx
               	cmpl	%r9d, %ecx
               	jl	<addr>
               	shlq	$0x3, %rsi
               	addq	%rsi, %rcx
               	nopw	(%rax,%rax)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$-0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	%rdx, 0x8(%rsp)
               	movq	%rdx, %rdi
               	callq	<addr>
               	movq	0x8(%rsp), %rdx
               	movl	<rip>, %r9d # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rsi
               	cmpl	%r9d, %ecx
               	jge	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rcx,8), %rdi
               	nopl	(%rax,%rax)
               	testq	%rdi, %rdi
               	jl	<addr>
               	leaq	<rip>, %r8 # <addr>
               	movq	(%r8,%rcx,8), %r8
               	imulq	%rdi, %r8
               	addq	%r8, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rcx,8), %rdi
               	cmpq	%rdx, %rdi
               	jl	<addr>
               	incq	%rcx
               	cmpl	%r9d, %ecx
               	jl	<addr>
               	shlq	$0x3, %rsi
               	addq	%rsi, %rcx
               	nopw	(%rax,%rax)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	%rdx, 0x8(%rsp)
               	movq	%rdx, %rdi
               	callq	<addr>
               	movq	0x8(%rsp), %rdx
               	movl	<rip>, %r9d # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rsi
               	cmpl	%r9d, %ecx
               	jge	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rcx,8), %rdi
               	nopl	(%rax,%rax)
               	testq	%rdi, %rdi
               	jl	<addr>
               	leaq	<rip>, %r8 # <addr>
               	movq	(%r8,%rcx,8), %r8
               	imulq	%rdi, %r8
               	addq	%r8, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rcx,8), %rdi
               	cmpq	%rdx, %rdi
               	jl	<addr>
               	incq	%rcx
               	cmpl	%r9d, %ecx
               	jl	<addr>
               	shlq	$0x3, %rsi
               	addq	%rsi, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	negq	%rsi
               	subq	%rcx, %rsi
               	leaq	-0x1(%rsi), %rcx
               	jmp	<addr>
               	negq	%rsi
               	subq	%rcx, %rsi
               	leaq	-0x1(%rsi), %rcx
               	jmp	<addr>
               	negq	%rsi
               	subq	%rcx, %rsi
               	leaq	-0x1(%rsi), %rcx
               	jmp	<addr>
               	negq	%rsi
               	subq	%rcx, %rsi
               	leaq	-0x1(%rsi), %rcx
               	jmp	<addr>
               	incq	%rdx
               	nop
               	cmpl	$0x2, %edx
               	jle	<addr>
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x9, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x8, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x7, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x6, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x3, %esi
               	movq	<rip>, %rdi # <addr>
               	movq	<rip>, %r8 # <addr>
               	imulq	%r8, %rdi
               	imulq	%rax, %rdi
               	addq	%rdi, %rdx
               	movq	<rip>, %rdi # <addr>
               	testq	%rdi, %rdi
               	jl	<addr>
               	movl	$0x4, %esi
               	jmp	<addr>
               	movl	$0x3, %esi
               	movq	<rip>, %rdi # <addr>
               	movq	<rip>, %r8 # <addr>
               	imulq	%r8, %rdi
               	imulq	%rax, %rdi
               	addq	%rdi, %rdx
               	movq	<rip>, %rdi # <addr>
               	testq	%rdi, %rdi
               	jl	<addr>
               	movl	$0x4, %esi
               	jmp	<addr>
               	movl	$0x2, %ecx
               	movq	<rip>, %rdi # <addr>
               	movq	<rip>, %r8 # <addr>
               	imulq	%r8, %rdi
               	imulq	%rax, %rdi
               	addq	%rdi, %rsi
               	movq	<rip>, %rdi # <addr>
               	testq	%rdi, %rdi
               	jl	<addr>
               	movl	$0x3, %ecx
               	movq	<rip>, %rdi # <addr>
               	movq	<rip>, %r8 # <addr>
               	imulq	%r8, %rdi
               	imulq	%rax, %rdi
               	addq	%rdi, %rsi
               	movq	<rip>, %rdi # <addr>
               	testq	%rdi, %rdi
               	jl	<addr>
               	movl	$0x4, %ecx
               	jmp	<addr>
               	movl	$0x3, %edx
               	movq	<rip>, %rsi # <addr>
               	movq	<rip>, %rdi # <addr>
               	imulq	%rdi, %rsi
               	shlq	%rsi
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jl	<addr>
               	movl	$0x4, %edx
               	jmp	<addr>
               	movl	$0x3, %edx
               	movq	<rip>, %rsi # <addr>
               	movq	<rip>, %rdi # <addr>
               	imulq	%rdi, %rsi
               	shlq	%rsi
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jl	<addr>
               	movl	$0x4, %edx
               	jmp	<addr>
               	movl	$0x3, %edx
               	movq	<rip>, %rsi # <addr>
               	movq	<rip>, %rdi # <addr>
               	imulq	%rdi, %rsi
               	shlq	%rsi
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jl	<addr>
               	movl	$0x4, %edx
               	jmp	<addr>
               	movl	$0x3, %edx
               	movq	<rip>, %rsi # <addr>
               	movq	<rip>, %rdi # <addr>
               	imulq	%rdi, %rsi
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jl	<addr>
               	movl	$0x4, %edx
               	jmp	<addr>
               	movl	$0x3, %edx
               	movq	<rip>, %rsi # <addr>
               	movq	<rip>, %rdi # <addr>
               	imulq	%rdi, %rsi
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jl	<addr>
               	movl	$0x4, %edx
               	jmp	<addr>
               	movl	$0x3, %edx
               	movq	<rip>, %rsi # <addr>
               	movq	<rip>, %rdi # <addr>
               	imulq	%rdi, %rsi
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jl	<addr>
               	movl	$0x4, %edx
               	jmp	<addr>
               	movl	$0x3, %ecx
               	movq	<rip>, %rdx # <addr>
               	movq	<rip>, %rsi # <addr>
               	imulq	%rsi, %rdx
               	shlq	%rdx
               	addq	%rdx, %rax
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	movl	$0x4, %ecx
               	jmp	<addr>
