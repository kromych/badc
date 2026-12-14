
strength_reduce_compound_divmod.x64:	file format elf64-x86-64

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

<plain>:
               	subq	$0xf8, %rsp
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	movl	$0xa, 0x10(%rsp)
               	movq	(%r8,%rcx,8), %rax
               	movslq	%eax, %rsi
               	imulq	$0x66666667, %rsi, %rax # imm = 0x66666667
               	sarq	$0x22, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	leal	(%rax,%rdx), %edi
               	imull	$0xa, %edi, %eax
               	movl	%esi, %r9d
               	subl	%eax, %r9d
               	movl	0x10(%rsp), %r10d
               	movl	%esi, %eax
               	cltd
               	idivl	%r10d
               	movq	%rax, %r10
               	movl	0x10(%rsp), %r11d
               	movl	%esi, %eax
               	cltd
               	idivl	%r11d
               	nopl	(%rax)
               	cmpl	%r10d, %edi
               	jne	<addr>
               	cmpl	%edx, %r9d
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movl	$0x92492493, %r8d       # imm = 0x92492493
               	leaq	<rip>, %r9 # <addr>
               	movl	$0x7, 0x18(%rsp)
               	movq	(%r9,%rcx,8), %rax
               	movslq	%eax, %rsi
               	movq	%rsi, %rax
               	imulq	%r8, %rax
               	sarq	$0x22, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	leal	(%rax,%rdx), %edi
               	imull	$0x7, %edi, %eax
               	movl	%esi, %r10d
               	subl	%eax, %r10d
               	movl	0x18(%rsp), %r11d
               	movl	%esi, %eax
               	cltd
               	idivl	%r11d
               	movq	%rax, %r11
               	movl	0x18(%rsp), %eax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movl	%esi, %eax
               	cltd
               	idivl	%r10d
               	nopl	(%rax)
               	cmpl	%r11d, %edi
               	movq	0x8(%rsp), %r10
               	jne	<addr>
               	cmpl	%edx, %r10d
               	jne	<addr>
               	incq	%rcx
               	nopw	(%rax,%rax)
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movl	$0x92492493, %r8d       # imm = 0x92492493
               	leaq	<rip>, %r9 # <addr>
               	movl	$0xfffffff9, 0x20(%rsp) # imm = 0xFFFFFFF9
               	movq	(%r9,%rcx,8), %rax
               	movslq	%eax, %rsi
               	movq	%rsi, %rax
               	imulq	%r8, %rax
               	sarq	$0x22, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addl	%edx, %eax
               	movl	%eax, %edi
               	negl	%edi
               	imull	$-0x7, %edi, %eax
               	movl	%esi, %r10d
               	subl	%eax, %r10d
               	movl	0x20(%rsp), %r11d
               	movl	%esi, %eax
               	cltd
               	idivl	%r11d
               	movq	%rax, %r11
               	movl	0x20(%rsp), %eax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movl	%esi, %eax
               	cltd
               	idivl	%r10d
               	cmpl	%r11d, %edi
               	movq	0x8(%rsp), %r10
               	jne	<addr>
               	nopl	(%rax)
               	cmpl	%edx, %r10d
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	movl	$0x10, 0x28(%rsp)
               	movq	(%r8,%rcx,8), %rax
               	movslq	%eax, %rsi
               	movq	%rsi, %rax
               	shrq	$0x3c, %rax
               	leaq	(%rsi,%rax), %rdi
               	movq	%rdi, %r9
               	sarq	$0x4, %r9
               	andl	$0xf, %edi
               	subl	%eax, %edi
               	movl	0x28(%rsp), %r10d
               	movl	%esi, %eax
               	cltd
               	idivl	%r10d
               	movq	%rax, %r10
               	movl	0x28(%rsp), %r11d
               	movl	%esi, %eax
               	cltd
               	idivl	%r11d
               	cmpl	%r10d, %r9d
               	jne	<addr>
               	cmpl	%edx, %edi
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	movl	$0xfffffff0, 0x30(%rsp) # imm = 0xFFFFFFF0
               	movq	(%r8,%rcx,8), %rax
               	movslq	%eax, %rsi
               	movq	%rsi, %rax
               	shrq	$0x3c, %rax
               	leaq	(%rsi,%rax), %rdi
               	movq	%rdi, %rdx
               	sarq	$0x4, %rdx
               	movl	%edx, %r9d
               	negl	%r9d
               	andl	$0xf, %edi
               	subl	%eax, %edi
               	movl	0x30(%rsp), %r10d
               	movl	%esi, %eax
               	cltd
               	idivl	%r10d
               	movq	%rax, %r10
               	movl	0x30(%rsp), %r11d
               	movl	%esi, %eax
               	cltd
               	idivl	%r11d
               	cmpl	%r10d, %r9d
               	jne	<addr>
               	nopl	(%rax,%rax)
               	cmpl	%edx, %edi
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x1, 0x38(%rsp)
               	movq	(%rdi,%rcx,8), %rsi
               	movl	0x38(%rsp), %r8d
               	movl	%esi, %eax
               	cltd
               	idivl	%r8d
               	movq	%rax, %r8
               	movl	0x38(%rsp), %r9d
               	movl	%esi, %eax
               	cltd
               	idivl	%r9d
               	cmpl	%r8d, %esi
               	jne	<addr>
               	testl	%edx, %edx
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %rdi # <addr>
               	jmp	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jge	<addr>
               	movl	$0xffffffff, 0x40(%rsp) # imm = 0xFFFFFFFF
               	movq	(%rdi,%rcx,8), %rsi
               	cmpl	$0x80000000, %esi       # imm = 0x80000000
               	je	<addr>
               	movl	%esi, %r8d
               	negl	%r8d
               	movl	0x40(%rsp), %r9d
               	movl	%esi, %eax
               	cltd
               	idivl	%r9d
               	movq	%rax, %r9
               	movl	0x40(%rsp), %r10d
               	movl	%esi, %eax
               	cltd
               	idivl	%r10d
               	cmpl	%r9d, %r8d
               	jne	<addr>
               	testl	%edx, %edx
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	movl	$0x7fffffff, 0x48(%rsp) # imm = 0x7FFFFFFF
               	movq	(%r8,%rcx,8), %rax
               	movslq	%eax, %rsi
               	imulq	$0x40000001, %rsi, %rax # imm = 0x40000001
               	sarq	$0x3d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	leal	(%rax,%rdx), %edi
               	imull	$0x7fffffff, %edi, %eax # imm = 0x7FFFFFFF
               	movl	%esi, %r9d
               	subl	%eax, %r9d
               	movl	0x48(%rsp), %r10d
               	movl	%esi, %eax
               	cltd
               	idivl	%r10d
               	movq	%rax, %r10
               	movl	0x48(%rsp), %r11d
               	movl	%esi, %eax
               	cltd
               	idivl	%r11d
               	cmpl	%r10d, %edi
               	jne	<addr>
               	cmpl	%edx, %r9d
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	movl	$0x80000000, 0x50(%rsp) # imm = 0x80000000
               	movq	(%r8,%rcx,8), %rax
               	movslq	%eax, %rsi
               	movq	%rsi, %rax
               	shrq	$0x21, %rax
               	leaq	(%rsi,%rax), %rdi
               	movq	%rdi, %rdx
               	sarq	$0x1f, %rdx
               	movl	%edx, %r9d
               	negl	%r9d
               	andl	$0x7fffffff, %edi       # imm = 0x7FFFFFFF
               	subl	%eax, %edi
               	movl	0x50(%rsp), %r10d
               	movl	%esi, %eax
               	cltd
               	idivl	%r10d
               	movq	%rax, %r10
               	movl	0x50(%rsp), %r11d
               	movl	%esi, %eax
               	cltd
               	idivl	%r11d
               	nop
               	cmpl	%r10d, %r9d
               	jne	<addr>
               	cmpl	%edx, %edi
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r9 # <addr>
               	movl	$0xa, 0x58(%rsp)
               	movq	(%r9,%rcx,8), %rsi
               	movl	%esi, %r8d
               	movq	%r8, %rax
               	shrq	%rax
               	imulq	$0x66666667, %rax, %rdi # imm = 0x66666667
               	shrq	$0x21, %rdi
               	imull	$0xa, %edi, %eax
               	subl	%eax, %r8d
               	movl	0x58(%rsp), %r10d
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r10d
               	movq	%rax, %r10
               	movl	0x58(%rsp), %r11d
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r11d
               	cmpl	%r10d, %edi
               	jne	<addr>
               	cmpl	%edx, %r8d
               	jne	<addr>
               	incq	%rcx
               	nop
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r9 # <addr>
               	movl	$0x7, 0x60(%rsp)
               	movq	(%r9,%rcx,8), %rdi
               	movl	%edi, %esi
               	imulq	$0x24924925, %rsi, %rax # imm = 0x24924925
               	shrq	$0x20, %rax
               	movq	%rsi, %rdx
               	subq	%rax, %rdx
               	shrq	%rdx
               	leaq	(%rdx,%rax), %r8
               	shrq	$0x2, %r8
               	imull	$0x7, %r8d, %eax
               	subl	%eax, %esi
               	movl	0x60(%rsp), %r10d
               	movl	%edi, %eax
               	xorl	%edx, %edx
               	divl	%r10d
               	movq	%rax, %r10
               	movl	0x60(%rsp), %r11d
               	movl	%edi, %eax
               	xorl	%edx, %edx
               	divl	%r11d
               	cmpl	%r10d, %r8d
               	jne	<addr>
               	cmpl	%edx, %esi
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	movl	$0x8, 0x68(%rsp)
               	movq	(%r8,%rcx,8), %rsi
               	movl	%esi, %edi
               	shrq	$0x3, %rdi
               	movl	%esi, %r9d
               	andl	$0x7, %r9d
               	movl	0x68(%rsp), %r10d
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r10d
               	movq	%rax, %r10
               	movl	0x68(%rsp), %r11d
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r11d
               	nopl	(%rax)
               	cmpl	%r10d, %edi
               	jne	<addr>
               	cmpl	%edx, %r9d
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x1, 0x70(%rsp)
               	movq	(%rdi,%rcx,8), %rsi
               	movl	0x70(%rsp), %r8d
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movq	%rax, %r8
               	movl	0x70(%rsp), %r9d
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	cmpl	%r8d, %esi
               	jne	<addr>
               	nopw	(%rax,%rax)
               	testl	%edx, %edx
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movl	$0x80000001, %edi       # imm = 0x80000001
               	leaq	<rip>, %r8 # <addr>
               	movl	$0x80000001, 0x78(%rsp) # imm = 0x80000001
               	movq	(%r8,%rcx,8), %rsi
               	cmpl	%edi, %esi
               	setae	%r9b
               	movzbq	%r9b, %r9
               	cmpl	%edi, %esi
               	setae	%al
               	movzbq	%al, %rax
               	imull	$0x80000001, %eax, %eax # imm = 0x80000001
               	movl	%esi, %r10d
               	subl	%eax, %r10d
               	movl	0x78(%rsp), %r11d
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r11d
               	movq	%rax, %r11
               	movl	0x78(%rsp), %eax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r10d
               	nopw	%cs:(%rax,%rax)
               	nopl	(%rax)
               	cmpl	%r11d, %r9d
               	movq	0x8(%rsp), %r10
               	jne	<addr>
               	cmpl	%edx, %r10d
               	jne	<addr>
               	incq	%rcx
               	nopw	(%rax,%rax)
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movl	$0xee6b2800, %edi       # imm = 0xEE6B2800
               	leaq	<rip>, %r8 # <addr>
               	movl	$0xee6b2800, 0x80(%rsp) # imm = 0xEE6B2800
               	movq	(%r8,%rcx,8), %rsi
               	cmpl	%edi, %esi
               	setae	%r9b
               	movzbq	%r9b, %r9
               	cmpl	%edi, %esi
               	setae	%al
               	movzbq	%al, %rax
               	imull	$0xee6b2800, %eax, %eax # imm = 0xEE6B2800
               	movl	%esi, %r10d
               	subl	%eax, %r10d
               	movl	0x80(%rsp), %r11d
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r11d
               	movq	%rax, %r11
               	movl	0x80(%rsp), %eax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r10d
               	nopw	%cs:(%rax,%rax)
               	nop
               	cmpl	%r11d, %r9d
               	movq	0x8(%rsp), %r10
               	jne	<addr>
               	cmpl	%edx, %r10d
               	jne	<addr>
               	incq	%rcx
               	nopw	(%rax,%rax)
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movl	$0xffffffff, %edi       # imm = 0xFFFFFFFF
               	leaq	<rip>, %r8 # <addr>
               	movl	$0xffffffff, 0x88(%rsp) # imm = 0xFFFFFFFF
               	movq	(%r8,%rcx,8), %rsi
               	cmpl	%edi, %esi
               	setae	%r9b
               	movzbq	%r9b, %r9
               	cmpl	%edi, %esi
               	setae	%al
               	movzbq	%al, %rax
               	imull	$-0x1, %eax, %eax
               	movl	%esi, %r10d
               	subl	%eax, %r10d
               	movl	0x88(%rsp), %r11d
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r11d
               	movq	%rax, %r11
               	movl	0x88(%rsp), %eax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r10d
               	cmpl	%r11d, %r9d
               	movq	0x8(%rsp), %r10
               	jne	<addr>
               	nop
               	cmpl	%edx, %r10d
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movabsq	$0x5555555555555555, %r8 # imm = 0x5555555555555555
               	movabsq	$0x6666666666666667, %r9 # imm = 0x6666666666666667
               	leaq	<rip>, %r10 # <addr>
               	jmp	<addr>
               	incq	%rcx
               	nop
               	cmpl	$0x18, %ecx
               	jge	<addr>
               	movq	$0xa, 0x90(%rsp)
               	movq	(%r10,%rcx,8), %rsi
               	cmpq	%r8, %rsi
               	je	<addr>
               	movq	%rsi, %rax
               	imulq	%r9
               	sarq	$0x2, %rdx
               	movq	%rdx, %rax
               	shrq	$0x3f, %rax
               	leaq	(%rdx,%rax), %rdi
               	imulq	$0xa, %rdi, %rax
               	movq	%rsi, %r11
               	subq	%rax, %r11
               	movq	0x90(%rsp), %rax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	%rsi, %rax
               	cqto
               	idivq	%r10
               	movq	0x90(%rsp), %rdx
               	movq	%rdx, %r10
               	movq	%rax, -0x18(%rsp)
               	movq	%rsi, %rax
               	cqto
               	idivq	%r10
               	movq	-0x18(%rsp), %rax
               	cmpq	%rax, %rdi
               	movq	0x8(%rsp), %r10
               	jne	<addr>
               	nopl	(%rax)
               	cmpq	%rdx, %r11
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movabsq	$0x20c49ba5e353f7cf, %r8 # imm = 0x20C49BA5E353F7CF
               	movabsq	$0x5555555555555555, %r9 # imm = 0x5555555555555555
               	leaq	<rip>, %r10 # <addr>
               	jmp	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jge	<addr>
               	movq	$-0x3e8, 0x98(%rsp)     # imm = 0xFC18
               	movq	(%r10,%rcx,8), %rsi
               	cmpq	%r9, %rsi
               	je	<addr>
               	movq	%rsi, %rax
               	imulq	%r8
               	sarq	$0x7, %rdx
               	movq	%rdx, %rax
               	shrq	$0x3f, %rax
               	addq	%rdx, %rax
               	movq	%rax, %rdi
               	negq	%rdi
               	imulq	$-0x3e8, %rdi, %rax     # imm = 0xFC18
               	movq	%rsi, %r11
               	subq	%rax, %r11
               	movq	0x98(%rsp), %rax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	%rsi, %rax
               	cqto
               	idivq	%r10
               	movq	0x98(%rsp), %rdx
               	movq	%rdx, %r10
               	movq	%rax, -0x18(%rsp)
               	movq	%rsi, %rax
               	cqto
               	idivq	%r10
               	movq	-0x18(%rsp), %rax
               	cmpq	%rax, %rdi
               	movq	0x8(%rsp), %r10
               	jne	<addr>
               	cmpq	%rdx, %r11
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movabsq	$0x5555555555555555, %r8 # imm = 0x5555555555555555
               	leaq	<rip>, %r9 # <addr>
               	jmp	<addr>
               	incq	%rcx
               	nopl	(%rax)
               	cmpl	$0x18, %ecx
               	jge	<addr>
               	movq	$0x1000, 0xa0(%rsp)     # imm = 0x1000
               	movq	(%r9,%rcx,8), %rsi
               	cmpq	%r8, %rsi
               	je	<addr>
               	movq	%rsi, %rax
               	sarq	$0x3f, %rax
               	shrq	$0x34, %rax
               	leaq	(%rsi,%rax), %rdi
               	movq	%rdi, %r10
               	sarq	$0xc, %r10
               	andq	$0xfff, %rdi            # imm = 0xFFF
               	subq	%rax, %rdi
               	movq	0xa0(%rsp), %r11
               	movq	%rsi, %rax
               	cqto
               	idivq	%r11
               	movq	%rax, %r11
               	movq	0xa0(%rsp), %rax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	%rsi, %rax
               	cqto
               	idivq	%r10
               	movq	0x8(%rsp), %r10
               	cmpq	%r11, %r10
               	jne	<addr>
               	cmpq	%rdx, %rdi
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movabsq	$-0x8000000000000000, %rdi # imm = 0x8000000000000000
               	leaq	<rip>, %r8 # <addr>
               	jmp	<addr>
               	incq	%rcx
               	nopw	(%rax,%rax)
               	cmpl	$0x18, %ecx
               	jge	<addr>
               	movq	$-0x1, 0xa8(%rsp)
               	movq	(%r8,%rcx,8), %rsi
               	cmpq	%rdi, %rsi
               	je	<addr>
               	movq	%rsi, %r9
               	negq	%r9
               	movq	0xa8(%rsp), %r10
               	movq	%rsi, %rax
               	cqto
               	idivq	%r10
               	movq	%rax, %r10
               	movq	0xa8(%rsp), %r11
               	movq	%rsi, %rax
               	cqto
               	idivq	%r11
               	cmpq	%r10, %r9
               	jne	<addr>
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movabsq	$-0x8000000000000000, %r8 # imm = 0x8000000000000000
               	movabsq	$0x5555555555555555, %r9 # imm = 0x5555555555555555
               	movabsq	$0x7fffffffffffffff, %r10 # imm = 0x7FFFFFFFFFFFFFFF
               	jmp	<addr>
               	incq	%rcx
               	nopl	(%rax)
               	cmpl	$0x18, %ecx
               	jge	<addr>
               	movq	%r8, 0xb0(%rsp)
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rcx,8), %rsi
               	nopl	(%rax)
               	cmpq	%r9, %rsi
               	je	<addr>
               	movq	%rsi, %rax
               	sarq	$0x3f, %rax
               	shrq	%rax
               	leaq	(%rsi,%rax), %rdi
               	movq	%rdi, %rdx
               	sarq	$0x3f, %rdx
               	movq	%rdx, %r11
               	negq	%r11
               	andq	%r10, %rdi
               	subq	%rax, %rdi
               	movq	0xb0(%rsp), %rax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	%rsi, %rax
               	cqto
               	idivq	%r10
               	movq	0xb0(%rsp), %rdx
               	movq	%rdx, %r10
               	movq	%rax, -0x18(%rsp)
               	movq	%rsi, %rax
               	cqto
               	idivq	%r10
               	movq	-0x18(%rsp), %rax
               	nopl	(%rax,%rax)
               	cmpq	%rax, %r11
               	movq	0x8(%rsp), %r10
               	jne	<addr>
               	cmpq	%rdx, %rdi
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movabsq	$0x5555555555555555, %r8 # imm = 0x5555555555555555
               	movabsq	$0x6666666666666667, %r9 # imm = 0x6666666666666667
               	leaq	<rip>, %r10 # <addr>
               	jmp	<addr>
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	$0x18, %ecx
               	jge	<addr>
               	movq	$0xa, 0xb8(%rsp)
               	movq	(%r10,%rcx,8), %rsi
               	cmpq	%r8, %rsi
               	je	<addr>
               	movq	%rsi, %rax
               	shrq	%rax
               	mulq	%r9
               	movq	%rdx, %rdi
               	shrq	%rdi
               	imulq	$0xa, %rdi, %rax
               	movq	%rsi, %r11
               	subq	%rax, %r11
               	movq	0xb8(%rsp), %rax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%r10
               	movq	0xb8(%rsp), %rdx
               	movq	%rdx, %r10
               	movq	%rax, -0x18(%rsp)
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%r10
               	movq	-0x18(%rsp), %rax
               	cmpq	%rax, %rdi
               	movq	0x8(%rsp), %r10
               	jne	<addr>
               	cmpq	%rdx, %r11
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	addl	$0x1, <rip> # <addr>
               	xorl	%esi, %esi
               	movabsq	$0x2492492492492493, %r8 # imm = 0x2492492492492493
               	movabsq	$0x5555555555555555, %r9 # imm = 0x5555555555555555
               	leaq	<rip>, %r10 # <addr>
               	jmp	<addr>
               	incq	%rsi
               	cmpl	$0x18, %esi
               	jge	<addr>
               	movq	$0x7, 0xc0(%rsp)
               	movq	(%r10,%rsi,8), %rcx
               	cmpq	%r9, %rcx
               	je	<addr>
               	movq	%rcx, %rax
               	mulq	%r8
               	movq	%rcx, %rax
               	subq	%rdx, %rax
               	shrq	%rax
               	leaq	(%rax,%rdx), %rdi
               	shrq	$0x2, %rdi
               	imulq	$0x7, %rdi, %rax
               	movq	%rcx, %r11
               	subq	%rax, %r11
               	movq	0xc0(%rsp), %rax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	%rcx, %rax
               	xorl	%edx, %edx
               	divq	%r10
               	movq	0xc0(%rsp), %rdx
               	movq	%rdx, %r10
               	movq	%rax, -0x18(%rsp)
               	movq	%rcx, %rax
               	xorl	%edx, %edx
               	divq	%r10
               	movq	-0x18(%rsp), %rax
               	nopl	(%rax,%rax)
               	cmpq	%rax, %rdi
               	movq	0x8(%rsp), %r10
               	jne	<addr>
               	cmpq	%rdx, %r11
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movabsq	$-0x7fffffffffffffff, %rdi # imm = 0x8000000000000001
               	movabsq	$0x5555555555555555, %r9 # imm = 0x5555555555555555
               	leaq	<rip>, %r10 # <addr>
               	jmp	<addr>
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	$0x18, %ecx
               	jge	<addr>
               	movq	%rdi, 0xc8(%rsp)
               	movq	(%r10,%rcx,8), %rsi
               	cmpq	%r9, %rsi
               	je	<addr>
               	cmpq	%rdi, %rsi
               	setae	%r8b
               	movzbq	%r8b, %r8
               	movq	%r8, %rax
               	imulq	%rdi, %rax
               	movq	%rsi, %r11
               	subq	%rax, %r11
               	movq	0xc8(%rsp), %rax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%r10
               	movq	0xc8(%rsp), %rdx
               	movq	%rdx, %r10
               	movq	%rax, -0x18(%rsp)
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%r10
               	movq	-0x18(%rsp), %rax
               	cmpq	%rax, %r8
               	movq	0x8(%rsp), %r10
               	jne	<addr>
               	cmpq	%rdx, %r11
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	addl	$0x1, <rip> # <addr>
               	xorl	%esi, %esi
               	movabsq	$-0x5c28f5c28f5c28f5, %r8 # imm = 0xA3D70A3D70A3D70B
               	movabsq	$0x5555555555555555, %r9 # imm = 0x5555555555555555
               	leaq	<rip>, %r10 # <addr>
               	jmp	<addr>
               	incq	%rsi
               	cmpl	$0x18, %esi
               	jge	<addr>
               	movq	$0x64, 0xd0(%rsp)
               	movq	(%r10,%rsi,8), %rcx
               	nopl	(%rax,%rax)
               	cmpq	%r9, %rcx
               	je	<addr>
               	movq	%rcx, %rax
               	imulq	%r8
               	leaq	(%rdx,%rcx), %rax
               	sarq	$0x6, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	leaq	(%rax,%rdx), %rdi
               	imulq	$0x64, %rdi, %rax
               	movq	%rcx, %r11
               	subq	%rax, %r11
               	movq	0xd0(%rsp), %rax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	%rcx, %rax
               	cqto
               	idivq	%r10
               	movq	0xd0(%rsp), %rdx
               	movq	%rdx, %r10
               	movq	%rax, -0x18(%rsp)
               	movq	%rcx, %rax
               	cqto
               	idivq	%r10
               	movq	-0x18(%rsp), %rax
               	nopl	(%rax)
               	cmpq	%rax, %rdi
               	movq	0x8(%rsp), %r10
               	jne	<addr>
               	cmpq	%rdx, %r11
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movabsq	$0x5555555555555555, %r8 # imm = 0x5555555555555555
               	movabsq	$0x5555555555555556, %r9 # imm = 0x5555555555555556
               	leaq	<rip>, %r10 # <addr>
               	jmp	<addr>
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	$0x18, %ecx
               	jge	<addr>
               	movq	$-0x3, 0xd8(%rsp)
               	movq	(%r10,%rcx,8), %rsi
               	cmpq	%r8, %rsi
               	je	<addr>
               	movq	%rsi, %rax
               	imulq	%r9
               	movq	%rdx, %rax
               	shrq	$0x3f, %rax
               	addq	%rdx, %rax
               	movq	%rax, %rdi
               	negq	%rdi
               	imulq	$-0x3, %rdi, %rax
               	movq	%rsi, %r11
               	subq	%rax, %r11
               	movq	0xd8(%rsp), %rax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	%rsi, %rax
               	cqto
               	idivq	%r10
               	movq	0xd8(%rsp), %rdx
               	movq	%rdx, %r10
               	movq	%rax, -0x18(%rsp)
               	movq	%rsi, %rax
               	cqto
               	idivq	%r10
               	movq	-0x18(%rsp), %rax
               	cmpq	%rax, %rdi
               	movq	0x8(%rsp), %r10
               	jne	<addr>
               	nopl	(%rax)
               	cmpq	%rdx, %r11
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movabsq	$0x28f5c28f5c28f5c3, %r8 # imm = 0x28F5C28F5C28F5C3
               	movabsq	$0x5555555555555555, %r9 # imm = 0x5555555555555555
               	leaq	<rip>, %r10 # <addr>
               	jmp	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jge	<addr>
               	movq	$0x64, 0xe0(%rsp)
               	movq	(%r10,%rcx,8), %rsi
               	cmpq	%r9, %rsi
               	je	<addr>
               	movq	%rsi, %rax
               	shrq	$0x2, %rax
               	mulq	%r8
               	movq	%rdx, %rdi
               	shrq	$0x2, %rdi
               	imulq	$0x64, %rdi, %rax
               	movq	%rsi, %r11
               	subq	%rax, %r11
               	movq	0xe0(%rsp), %rax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%r10
               	movq	0xe0(%rsp), %rdx
               	movq	%rdx, %r10
               	movq	%rax, -0x18(%rsp)
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%r10
               	movq	-0x18(%rsp), %rax
               	nop
               	cmpq	%rax, %rdi
               	movq	0x8(%rsp), %r10
               	jne	<addr>
               	cmpq	%rdx, %r11
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	addl	$0x1, <rip> # <addr>
               	xorl	%esi, %esi
               	movabsq	$0x2492492492492493, %r8 # imm = 0x2492492492492493
               	movabsq	$0x5555555555555555, %r9 # imm = 0x5555555555555555
               	leaq	<rip>, %r10 # <addr>
               	jmp	<addr>
               	incq	%rsi
               	nopl	(%rax,%rax)
               	cmpl	$0x18, %esi
               	jge	<addr>
               	movq	$0x7, 0xe8(%rsp)
               	movq	(%r10,%rsi,8), %rcx
               	cmpq	%r9, %rcx
               	je	<addr>
               	movq	%rcx, %rax
               	mulq	%r8
               	movq	%rcx, %rax
               	subq	%rdx, %rax
               	shrq	%rax
               	leaq	(%rax,%rdx), %rdi
               	shrq	$0x2, %rdi
               	imulq	$0x7, %rdi, %rax
               	movq	%rcx, %r11
               	subq	%rax, %r11
               	movq	0xe8(%rsp), %rax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	%rcx, %rax
               	xorl	%edx, %edx
               	divq	%r10
               	movq	0xe8(%rsp), %rdx
               	movq	%rdx, %r10
               	movq	%rax, -0x18(%rsp)
               	movq	%rcx, %rax
               	xorl	%edx, %edx
               	divq	%r10
               	movq	-0x18(%rsp), %rax
               	cmpq	%rax, %rdi
               	movq	0x8(%rsp), %r10
               	jne	<addr>
               	nop
               	cmpq	%rdx, %r11
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xf8, %rsp
               	retq

<converted>:
               	subq	$0xc8, %rsp
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	movl	$0x3, 0x18(%rsp)
               	movq	(%r8,%rcx,8), %rax
               	movsbq	%al, %rsi
               	imulq	$0x55555556, %rsi, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	leal	(%rax,%rdx), %edi
               	leal	(%rdi,%rdi,2), %eax
               	movl	%esi, %r9d
               	subl	%eax, %r9d
               	movslq	0x18(%rsp), %r10
               	movq	%rsi, %rax
               	cqto
               	idivq	%r10
               	movsbq	%al, %r10
               	movslq	0x18(%rsp), %r11
               	movq	%rsi, %rax
               	cqto
               	idivq	%r11
               	cmpl	%r10d, %edi
               	jne	<addr>
               	cmpl	%edx, %r9d
               	jne	<addr>
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	movl	$0xfffffffb, 0x20(%rsp) # imm = 0xFFFFFFFB
               	movq	(%r8,%rcx,8), %rax
               	movsbq	%al, %rsi
               	imulq	$0x66666667, %rsi, %rax # imm = 0x66666667
               	sarq	$0x21, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addl	%edx, %eax
               	movl	%eax, %edi
               	negl	%edi
               	imull	$-0x5, %edi, %eax
               	movl	%esi, %r9d
               	subl	%eax, %r9d
               	movslq	0x20(%rsp), %r10
               	movq	%rsi, %rax
               	cqto
               	idivq	%r10
               	movsbq	%al, %r10
               	movslq	0x20(%rsp), %r11
               	movq	%rsi, %rax
               	cqto
               	idivq	%r11
               	cmpl	%r10d, %edi
               	jne	<addr>
               	cmpl	%edx, %r9d
               	jne	<addr>
               	incq	%rcx
               	nopl	(%rax)
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %rdi # <addr>
               	movl	$0xffffffff, 0x28(%rsp) # imm = 0xFFFFFFFF
               	movq	(%rdi,%rcx,8), %rax
               	movsbq	%al, %rsi
               	movl	%esi, %eax
               	negl	%eax
               	movsbq	%al, %r8
               	movslq	0x28(%rsp), %r9
               	movq	%rsi, %rax
               	cqto
               	idivq	%r9
               	movsbq	%al, %r9
               	movslq	0x28(%rsp), %r10
               	movq	%rsi, %rax
               	cqto
               	idivq	%r10
               	cmpl	%r9d, %r8d
               	jne	<addr>
               	nopl	(%rax,%rax)
               	testl	%edx, %edx
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r9 # <addr>
               	movl	$0x3, 0x30(%rsp)
               	movq	(%r9,%rcx,8), %rsi
               	andq	$0xff, %rsi
               	imulq	$0x55555556, %rsi, %rdi # imm = 0x55555556
               	shrq	$0x20, %rdi
               	leal	(%rdi,%rdi,2), %eax
               	movl	%esi, %r10d
               	subl	%eax, %r10d
               	movslq	0x30(%rsp), %r8
               	movq	%rsi, %rax
               	cqto
               	idivq	%r8
               	movq	%rax, %r8
               	andl	$0xff, %r8d
               	movslq	0x30(%rsp), %r11
               	movq	%rsi, %rax
               	cqto
               	idivq	%r11
               	cmpl	%r8d, %edi
               	jne	<addr>
               	cmpl	%edx, %r10d
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	movl	$0x10, 0x38(%rsp)
               	movq	(%r8,%rcx,8), %rsi
               	andq	$0xff, %rsi
               	movq	%rsi, %r9
               	shrq	$0x4, %r9
               	movl	%esi, %r10d
               	andl	$0xf, %r10d
               	movslq	0x38(%rsp), %rdi
               	movq	%rsi, %rax
               	cqto
               	idivq	%rdi
               	movq	%rax, %rdi
               	andl	$0xff, %edi
               	movslq	0x38(%rsp), %r11
               	movq	%rsi, %rax
               	cqto
               	idivq	%r11
               	nopl	(%rax)
               	cmpl	%edi, %r9d
               	jne	<addr>
               	cmpl	%edx, %r10d
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movl	$0x92492493, %r8d       # imm = 0x92492493
               	leaq	<rip>, %r9 # <addr>
               	movl	$0xfffffff9, 0x40(%rsp) # imm = 0xFFFFFFF9
               	movq	(%r9,%rcx,8), %rsi
               	andq	$0xff, %rsi
               	movq	%rsi, %rax
               	imulq	%r8, %rax
               	sarq	$0x22, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addl	%edx, %eax
               	negl	%eax
               	movl	%eax, %r10d
               	andl	$0xff, %r10d
               	imull	$-0x7, %eax, %eax
               	movl	%esi, %r11d
               	subl	%eax, %r11d
               	movslq	0x40(%rsp), %rdi
               	movq	%rsi, %rax
               	cqto
               	idivq	%rdi
               	movq	%rax, %rdi
               	andl	$0xff, %edi
               	movslq	0x40(%rsp), %rax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	%rsi, %rax
               	cqto
               	idivq	%r10
               	movq	0x8(%rsp), %r10
               	nopl	(%rax)
               	cmpl	%edi, %r10d
               	jne	<addr>
               	cmpl	%edx, %r11d
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	movl	$0xa, 0x48(%rsp)
               	movq	(%r8,%rcx,8), %rax
               	movswq	%ax, %rsi
               	imulq	$0x66666667, %rsi, %rax # imm = 0x66666667
               	sarq	$0x22, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	leal	(%rax,%rdx), %edi
               	imull	$0xa, %edi, %eax
               	movl	%esi, %r9d
               	subl	%eax, %r9d
               	movslq	0x48(%rsp), %r10
               	movq	%rsi, %rax
               	cqto
               	idivq	%r10
               	movswq	%ax, %r10
               	movslq	0x48(%rsp), %r11
               	movq	%rsi, %rax
               	cqto
               	idivq	%r11
               	nopw	(%rax,%rax)
               	cmpl	%r10d, %edi
               	jne	<addr>
               	cmpl	%edx, %r9d
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %rdi # <addr>
               	movl	$0xffffffff, 0x50(%rsp) # imm = 0xFFFFFFFF
               	movq	(%rdi,%rcx,8), %rax
               	movswq	%ax, %rsi
               	movl	%esi, %eax
               	negl	%eax
               	movswq	%ax, %r8
               	movslq	0x50(%rsp), %r9
               	movq	%rsi, %rax
               	cqto
               	idivq	%r9
               	movswq	%ax, %r9
               	movslq	0x50(%rsp), %r10
               	movq	%rsi, %rax
               	cqto
               	idivq	%r10
               	cmpl	%r9d, %r8d
               	jne	<addr>
               	testl	%edx, %edx
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r9 # <addr>
               	movl	$0x3e8, 0x58(%rsp)      # imm = 0x3E8
               	movq	(%r9,%rcx,8), %rsi
               	andq	$0xffff, %rsi           # imm = 0xFFFF
               	imulq	$0x418938, %rsi, %rdi   # imm = 0x418938
               	shrq	$0x20, %rdi
               	imull	$0x3e8, %edi, %eax      # imm = 0x3E8
               	movl	%esi, %r10d
               	subl	%eax, %r10d
               	movslq	0x58(%rsp), %r8
               	movq	%rsi, %rax
               	cqto
               	idivq	%r8
               	movq	%rax, %r8
               	andl	$0xffff, %r8d           # imm = 0xFFFF
               	movslq	0x58(%rsp), %r11
               	movq	%rsi, %rax
               	cqto
               	idivq	%r11
               	nopl	(%rax,%rax)
               	cmpl	%r8d, %edi
               	jne	<addr>
               	cmpl	%edx, %r10d
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	movl	$0x7, 0x60(%rsp)
               	movq	(%r8,%rcx,8), %rsi
               	andq	$0xffff, %rsi           # imm = 0xFFFF
               	imulq	$0x24924925, %rsi, %rdi # imm = 0x24924925
               	shrq	$0x20, %rdi
               	imull	$0x7, %edi, %eax
               	movl	%esi, %r9d
               	subl	%eax, %r9d
               	movl	0x60(%rsp), %r10d
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r10d
               	movq	%rax, %r10
               	movl	0x60(%rsp), %r11d
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r11d
               	cmpl	%r10d, %edi
               	jne	<addr>
               	nopl	(%rax)
               	cmpl	%edx, %r9d
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movl	$0xaaaaaaab, %r9d       # imm = 0xAAAAAAAB
               	leaq	<rip>, %r10 # <addr>
               	movl	$0x3, 0x68(%rsp)
               	movq	(%r10,%rcx,8), %rsi
               	movl	%esi, %r8d
               	movq	%r8, %rdi
               	imulq	%r9, %rdi
               	shrq	$0x21, %rdi
               	leal	(%rdi,%rdi,2), %eax
               	subl	%eax, %r8d
               	movl	0x68(%rsp), %r11d
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r11d
               	movq	%rax, %r11
               	movl	0x68(%rsp), %eax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r10d
               	cmpl	%r11d, %edi
               	movq	0x8(%rsp), %r10
               	jne	<addr>
               	nopw	(%rax,%rax)
               	cmpl	%edx, %r8d
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	movl	$0x80000000, 0x70(%rsp) # imm = 0x80000000
               	movq	(%r8,%rcx,8), %rsi
               	movl	%esi, %edi
               	shrq	$0x1f, %rdi
               	movl	%esi, %r9d
               	andl	$0x7fffffff, %r9d       # imm = 0x7FFFFFFF
               	movl	0x70(%rsp), %r10d
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r10d
               	movq	%rax, %r10
               	movl	0x70(%rsp), %r11d
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r11d
               	nopl	(%rax)
               	cmpl	%r10d, %edi
               	jne	<addr>
               	cmpl	%edx, %r9d
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	movq	$0x3, 0x78(%rsp)
               	movq	(%r8,%rcx,8), %rax
               	movslq	%eax, %rsi
               	imulq	$0x55555556, %rsi, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	leal	(%rax,%rdx), %edi
               	leal	(%rdi,%rdi,2), %eax
               	movl	%esi, %r9d
               	subl	%eax, %r9d
               	movq	0x78(%rsp), %r10
               	movq	%rsi, %rax
               	cqto
               	idivq	%r10
               	movq	%rax, %r10
               	movq	0x78(%rsp), %r11
               	movq	%rsi, %rax
               	cqto
               	idivq	%r11
               	cmpl	%r10d, %edi
               	jne	<addr>
               	nop
               	cmpl	%edx, %r9d
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movabsq	$0x100000000, %rdi      # imm = 0x100000000
               	leaq	<rip>, %r8 # <addr>
               	movq	%rdi, 0x80(%rsp)
               	movq	(%r8,%rcx,8), %rax
               	movslq	%eax, %rsi
               	movq	0x80(%rsp), %r9
               	movq	%rsi, %rax
               	cqto
               	idivq	%r9
               	movq	%rax, %r9
               	movq	0x80(%rsp), %r10
               	movq	%rsi, %rax
               	cqto
               	idivq	%r10
               	nopl	(%rax)
               	testl	%r9d, %r9d
               	jne	<addr>
               	cmpl	%edx, %esi
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movabsq	$0x2492492492492493, %r8 # imm = 0x2492492492492493
               	leaq	<rip>, %r9 # <addr>
               	movq	$0x7, 0x88(%rsp)
               	movq	(%r9,%rcx,8), %rax
               	movslq	%eax, %rsi
               	movq	%rsi, %rax
               	mulq	%r8
               	movq	%rsi, %rax
               	subq	%rdx, %rax
               	shrq	%rax
               	leaq	(%rax,%rdx), %rdi
               	shrq	$0x2, %rdi
               	imull	$0x7, %edi, %eax
               	movl	%esi, %r10d
               	subl	%eax, %r10d
               	movq	0x88(%rsp), %r11
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%r11
               	movq	%rax, %r11
               	movq	0x88(%rsp), %rax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%r10
               	cmpl	%r11d, %edi
               	movq	0x8(%rsp), %r10
               	jne	<addr>
               	nop
               	cmpl	%edx, %r10d
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	movq	$0x7, 0x90(%rsp)
               	movq	(%r8,%rcx,8), %rdi
               	movl	%edi, %eax
               	imulq	$0x24924925, %rax, %rdx # imm = 0x24924925
               	shrq	$0x20, %rdx
               	movq	%rax, %rsi
               	subq	%rdx, %rsi
               	shrq	%rsi
               	addq	%rdx, %rsi
               	shrq	$0x2, %rsi
               	imull	$0x7, %esi, %edx
               	movl	%eax, %r9d
               	subl	%edx, %r9d
               	movq	0x90(%rsp), %r10
               	cqto
               	idivq	%r10
               	movq	%rax, %r10
               	movl	%edi, %eax
               	movq	0x90(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	nopw	(%rax,%rax)
               	cmpl	%r10d, %esi
               	jne	<addr>
               	cmpl	%edx, %r9d
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movabsq	$0x4924924924924925, %r8 # imm = 0x4924924924924925
               	leaq	<rip>, %r9 # <addr>
               	movq	$-0x7, 0x98(%rsp)
               	movq	(%r9,%rcx,8), %rdi
               	movl	%edi, %esi
               	movq	%rsi, %rax
               	imulq	%r8
               	sarq	%rdx
               	movq	%rdx, %rax
               	shrq	$0x3f, %rax
               	addl	%edx, %eax
               	movl	%eax, %r10d
               	negl	%r10d
               	negl	%eax
               	imull	$-0x7, %eax, %eax
               	subl	%eax, %esi
               	movl	%edi, %edi
               	movq	0x98(%rsp), %r11
               	movq	%rdi, %rax
               	cqto
               	idivq	%r11
               	movq	%rax, %r11
               	movq	0x98(%rsp), %rax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	%rdi, %rax
               	cqto
               	idivq	%r10
               	movq	0x8(%rsp), %r10
               	nopl	(%rax,%rax)
               	cmpl	%r11d, %r10d
               	jne	<addr>
               	cmpl	%edx, %esi
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	movq	$0xa, 0xa0(%rsp)
               	movq	(%r8,%rcx,8), %rax
               	movl	%eax, %esi
               	movq	%rsi, %rax
               	shrq	%rax
               	imulq	$0x66666667, %rax, %rdi # imm = 0x66666667
               	shrq	$0x21, %rdi
               	imull	$0xa, %edi, %eax
               	movl	%esi, %r9d
               	subl	%eax, %r9d
               	movq	0xa0(%rsp), %r10
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%r10
               	movq	%rax, %r10
               	movq	0xa0(%rsp), %r11
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%r11
               	nopl	(%rax)
               	cmpl	%r10d, %edi
               	jne	<addr>
               	cmpl	%edx, %r9d
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movabsq	$-0x1c71c71c71c71c71, %rdi # imm = 0xE38E38E38E38E38F
               	leaq	<rip>, %r8 # <addr>
               	movq	$0x9, 0xa8(%rsp)
               	movq	(%r8,%rcx,8), %rax
               	movswq	%ax, %rsi
               	movq	%rsi, %rax
               	mulq	%rdi
               	shrq	$0x3, %rdx
               	movswq	%dx, %r9
               	leal	(%rdx,%rdx,8), %eax
               	movl	%esi, %r10d
               	subl	%eax, %r10d
               	movq	0xa8(%rsp), %r11
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%r11
               	movswq	%ax, %r11
               	movq	0xa8(%rsp), %rax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%r10
               	movswq	%dx, %rax
               	nopw	%cs:(%rax,%rax)
               	nop
               	cmpl	%r11d, %r9d
               	movq	0x8(%rsp), %r10
               	jne	<addr>
               	cmpl	%eax, %r10d
               	jne	<addr>
               	incq	%rcx
               	nopw	(%rax,%rax)
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movabsq	$0x5555555555555555, %r8 # imm = 0x5555555555555555
               	movabsq	$0x6666666666666667, %r9 # imm = 0x6666666666666667
               	leaq	<rip>, %r10 # <addr>
               	jmp	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jge	<addr>
               	movl	$0xfffffff6, 0xb0(%rsp) # imm = 0xFFFFFFF6
               	movq	(%r10,%rcx,8), %rsi
               	cmpq	%r8, %rsi
               	je	<addr>
               	movq	%rsi, %rax
               	imulq	%r9
               	sarq	$0x2, %rdx
               	movq	%rdx, %rax
               	shrq	$0x3f, %rax
               	addq	%rdx, %rax
               	movq	%rax, %rdi
               	negq	%rdi
               	imulq	$-0xa, %rdi, %rax
               	movq	%rsi, %r11
               	subq	%rax, %r11
               	movslq	0xb0(%rsp), %rax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	%rsi, %rax
               	cqto
               	idivq	%r10
               	movslq	0xb0(%rsp), %rdx
               	movq	%rdx, %r10
               	movq	%rax, -0x18(%rsp)
               	movq	%rsi, %rax
               	cqto
               	idivq	%r10
               	movq	-0x18(%rsp), %rax
               	cmpq	%rax, %rdi
               	movq	0x8(%rsp), %r10
               	jne	<addr>
               	cmpq	%rdx, %r11
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xc8, %rsp
               	retq
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movabsq	$0x5555555555555555, %r8 # imm = 0x5555555555555555
               	movabsq	$0x6666666666666667, %r9 # imm = 0x6666666666666667
               	leaq	<rip>, %r10 # <addr>
               	jmp	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jge	<addr>
               	movl	$0xa, 0xb8(%rsp)
               	movq	(%r10,%rcx,8), %rsi
               	nopl	(%rax,%rax)
               	cmpq	%r8, %rsi
               	je	<addr>
               	movq	%rsi, %rax
               	shrq	%rax
               	mulq	%r9
               	movq	%rdx, %rdi
               	shrq	%rdi
               	imulq	$0xa, %rdi, %rax
               	movq	%rsi, %r11
               	subq	%rax, %r11
               	movslq	0xb8(%rsp), %rax
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%r10
               	movslq	0xb8(%rsp), %rdx
               	movq	%rdx, %r10
               	movq	%rax, -0x18(%rsp)
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%r10
               	movq	-0x18(%rsp), %rax
               	cmpq	%rax, %rdi
               	movq	0x8(%rsp), %r10
               	jne	<addr>
               	nopl	(%rax)
               	cmpq	%rdx, %r11
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xc8, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	addq	$0xc8, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addq	$0xc8, %rsp
               	retq

<main>:
               	subq	$0xa0, %rsp
               	pushq	%rbx
               	movq	$0x0, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$-0x2, <rip> # <addr>
               	movq	$0x7fffffff, <rip> # imm = 0x7FFFFFFF
                                                # <addr>
               	movq	$-0x80000000, <rip> # imm = 0x80000000
                                                # <addr>
               	movabsq	$0x7fffffffffffffff, %rax # imm = 0x7FFFFFFFFFFFFFFF
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, <rip> # <addr>
               	movl	$0xffffffff, %eax       # imm = 0xFFFFFFFF
               	movq	%rax, <rip> # <addr>
               	movq	$0x7f, <rip> # <addr>
               	movq	$-0x80, <rip> # <addr>
               	movq	$0xff, <rip> # <addr>
               	movq	$0x7fff, <rip> # imm = 0x7FFF
                                                # <addr>
               	movq	$-0x8000, <rip> # imm = 0x8000
                                                # <addr>
               	movq	$0xffff, <rip> # imm = 0xFFFF
                                                # <addr>
               	movabsq	$0x2ceaee21bf46bc00, %rax # imm = 0x2CEAEE21BF46BC00
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x557f8ab2e5e572b1, %rax # imm = 0xAA80754D1A1A8D4F
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x4c3b6fb592d876ce, %rax # imm = 0xB3C4904A6D278932
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x439630bd897b92e7, %rax # imm = 0xBC69CF4276846D19
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x377b2fd56a5b15b4, %rax # imm = 0x377B2FD56A5B15B4
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x64d815deeaf29df3, %rax # imm = 0x64D815DEEAF29DF3
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x991eff24d282dfa, %rax # imm = 0xF66E100DB2D7D206
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x1069e6a57e06665d, %rax # imm = 0x1069E6A57E06665D
               	movq	%rax, <rip> # <addr>
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	popq	%rbx
               	addq	$0xa0, %rsp
               	retq
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	popq	%rbx
               	addq	$0xa0, %rsp
               	retq
               	addl	$0x1, <rip> # <addr>
               	leaq	<rip>, %rsi # <addr>
               	xorl	%ecx, %ecx
               	movq	(%rsi,%rcx,8), %rax
               	movl	%eax, 0x78(%rsp)
               	movq	(%rsi,%rcx,8), %rax
               	movl	%eax, 0x80(%rsp)
               	movl	$0xa, 0x88(%rsp)
               	movslq	0x78(%rsp), %rax
               	imulq	$0x66666667, %rax, %rax # imm = 0x66666667
               	sarq	$0x22, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addl	%edx, %eax
               	movl	%eax, 0x78(%rsp)
               	movslq	0x80(%rsp), %rax
               	movslq	0x88(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movl	%eax, 0x80(%rsp)
               	movl	0x78(%rsp), %eax
               	movl	0x80(%rsp), %edx
               	cmpl	%edx, %eax
               	jne	<addr>
               	movq	(%rsi,%rcx,8), %rax
               	movl	%eax, 0x78(%rsp)
               	movq	(%rsi,%rcx,8), %rax
               	movl	%eax, 0x80(%rsp)
               	movslq	0x78(%rsp), %rdx
               	imulq	$0x66666667, %rdx, %rax # imm = 0x66666667
               	sarq	$0x22, %rax
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	addl	%edi, %eax
               	imull	$0xa, %eax, %eax
               	subl	%eax, %edx
               	movl	%edx, 0x78(%rsp)
               	movslq	0x80(%rsp), %rax
               	movslq	0x88(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movl	%edx, 0x80(%rsp)
               	movl	0x78(%rsp), %eax
               	movl	0x80(%rsp), %edx
               	cmpl	%edx, %eax
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx,%rax,8), %rsi
               	movl	%esi, 0x18(%rsp,%rax,4)
               	movq	0x8(%rdx,%rax,8), %rsi
               	movl	%esi, 0x1c(%rsp,%rax,4)
               	movq	0x10(%rdx,%rax,8), %rsi
               	movl	%esi, 0x20(%rsp,%rax,4)
               	movq	0x18(%rdx,%rax,8), %rdx
               	movl	%edx, 0x24(%rsp,%rax,4)
               	addq	$0x4, %rax
               	cmpl	$0x18, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0xfffffff7, 0x90(%rsp) # imm = 0xFFFFFFF7
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rcx,8), %rax
               	movl	0x90(%rsp), %esi
               	cltd
               	idivl	%esi
               	movslq	%eax, %rax
               	movslq	0x18(%rsp,%rcx,4), %rdx
               	imulq	$0x38e38e39, %rdx, %rdx # imm = 0x38E38E39
               	sarq	$0x21, %rdx
               	movq	%rdx, %rsi
               	shrq	$0x3f, %rsi
               	addq	%rsi, %rdx
               	movq	%rdx, %rsi
               	negq	%rsi
               	movl	%esi, 0x18(%rsp,%rcx,4)
               	cmpl	%eax, %esi
               	jne	<addr>
               	cmpl	%eax, %esi
               	jne	<addr>
               	movslq	0x90(%rsp), %r8
               	cqto
               	idivq	%r8
               	imulq	$0x38e38e39, %rsi, %rax # imm = 0x38E38E39
               	sarq	$0x21, %rax
               	movq	%rax, %r8
               	shrq	$0x3f, %r8
               	addl	%r8d, %eax
               	negl	%eax
               	imull	$-0x9, %eax, %eax
               	subl	%eax, %esi
               	movl	%esi, 0x18(%rsp,%rcx,4)
               	nopl	(%rax)
               	cmpl	%edx, %esi
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x18, %ecx
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	movabsq	$-0x100000000, %rdi     # imm = 0xFFFFFFFF00000000
               	xorl	%r8d, %r8d
               	movl	$0x3, 0x98(%rsp)
               	leaq	<rip>, %r11 # <addr>
               	movq	(%r11,%r8,8), %rax
               	movl	%eax, %r9d
               	andl	$0x7ff, %r9d            # imm = 0x7FF
               	movl	%ecx, %edx
               	andl	$0xfffff800, %edx       # imm = 0xFFFFF800
               	orl	%r9d, %edx
               	andl	%edi, %ecx
               	orl	%edx, %ecx
               	movq	%rax, %r10
               	shlq	$0x35, %r10
               	sarq	$0x35, %r10
               	andl	$0x7ff, %r10d           # imm = 0x7FF
               	movl	%esi, %r9d
               	andl	$0xfffff800, %r9d       # imm = 0xFFFFF800
               	orl	%r10d, %r9d
               	andl	%edi, %esi
               	orl	%r9d, %esi
               	andl	$0x1fff, %eax           # imm = 0x1FFF
               	andl	$0xff0007ff, %edx       # imm = 0xFF0007FF
               	shll	$0xb, %eax
               	orl	%eax, %edx
               	andl	%edi, %ecx
               	orl	%edx, %ecx
               	andl	$0xff0007ff, %r9d       # imm = 0xFF0007FF
               	orl	%eax, %r9d
               	andl	%edi, %esi
               	orl	%r9d, %esi
               	movq	(%r11,%r8,8), %rax
               	andq	$0xffffff, %rcx         # imm = 0xFFFFFF
               	shlq	$0x18, %rax
               	orq	%rax, %rcx
               	sarq	$0x18, %rax
               	andq	$0xffffff, %rsi         # imm = 0xFFFFFF
               	shlq	$0x18, %rax
               	orq	%rax, %rsi
               	movq	%rsi, %rax
               	shlq	$0x35, %rax
               	sarq	$0x35, %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addl	%edx, %eax
               	andl	$0x7ff, %eax            # imm = 0x7FF
               	movl	%esi, %r9d
               	andl	$0xfffff800, %r9d       # imm = 0xFFFFF800
               	orl	%eax, %r9d
               	andq	%rdi, %rsi
               	movl	%r9d, %ebx
               	orq	%rbx, %rsi
               	movq	%rcx, %rax
               	shlq	$0x35, %rax
               	sarq	$0x35, %rax
               	movslq	0x98(%rsp), %r10
               	cqto
               	idivq	%r10
               	andl	$0x7ff, %eax            # imm = 0x7FF
               	movl	%ecx, %r10d
               	andl	$0xfffff800, %r10d      # imm = 0xFFFFF800
               	orl	%eax, %r10d
               	andq	%rdi, %rcx
               	movl	%r10d, %eax
               	orq	%rax, %rcx
               	sarq	$0xb, %rbx
               	andq	$0x1fff, %rbx           # imm = 0x1FFF
               	imulq	$0x55555556, %rbx, %rdx # imm = 0x55555556
               	shrq	$0x20, %rdx
               	andl	$0xff0007ff, %r9d       # imm = 0xFF0007FF
               	shll	$0xb, %edx
               	orl	%edx, %r9d
               	andq	%rdi, %rsi
               	movl	%r9d, %edx
               	orq	%rdx, %rsi
               	sarq	$0xb, %rax
               	andq	$0x1fff, %rax           # imm = 0x1FFF
               	movslq	0x98(%rsp), %r9
               	cqto
               	idivq	%r9
               	andl	$0x1fff, %eax           # imm = 0x1FFF
               	andl	$0xff0007ff, %r10d      # imm = 0xFF0007FF
               	shll	$0xb, %eax
               	orl	%eax, %r10d
               	andq	%rdi, %rcx
               	movl	%r10d, %eax
               	orq	%rax, %rcx
               	movq	%rsi, %rax
               	sarq	$0x18, %rax
               	shlq	$0x18, %rax
               	sarq	$0x18, %rax
               	movabsq	$0x5555555555555556, %rbx # imm = 0x5555555555555556
               	imulq	%rbx
               	movq	%rdx, %rax
               	shrq	$0x3f, %rax
               	addq	%rdx, %rax
               	andq	$0xffffff, %rsi         # imm = 0xFFFFFF
               	shlq	$0x18, %rax
               	orq	%rax, %rsi
               	movq	%rcx, %rax
               	sarq	$0x18, %rax
               	shlq	$0x18, %rax
               	sarq	$0x18, %rax
               	movslq	0x98(%rsp), %r9
               	cqto
               	idivq	%r9
               	andq	$0xffffff, %rcx         # imm = 0xFFFFFF
               	shlq	$0x18, %rax
               	orq	%rax, %rcx
               	movq	%rsi, %rax
               	shlq	$0x35, %rax
               	sarq	$0x35, %rax
               	movq	%rcx, %rdx
               	shlq	$0x35, %rdx
               	sarq	$0x35, %rdx
               	cmpl	%edx, %eax
               	jne	<addr>
               	movl	%esi, %eax
               	sarq	$0xb, %rax
               	andl	$0x1fff, %eax           # imm = 0x1FFF
               	movl	%ecx, %edx
               	sarq	$0xb, %rdx
               	andl	$0x1fff, %edx           # imm = 0x1FFF
               	cmpl	%edx, %eax
               	jne	<addr>
               	movq	%rsi, %rax
               	sarq	$0x18, %rax
               	shlq	$0x18, %rax
               	sarq	$0x18, %rax
               	movq	%rcx, %rdx
               	sarq	$0x18, %rdx
               	shlq	$0x18, %rdx
               	sarq	$0x18, %rdx
               	cmpq	%rdx, %rax
               	jne	<addr>
               	movq	(%r11,%r8,8), %rax
               	movl	%eax, %r9d
               	andl	$0x7ff, %r9d            # imm = 0x7FF
               	movl	%ecx, %edx
               	andl	$0xfffff800, %edx       # imm = 0xFFFFF800
               	orl	%r9d, %edx
               	andl	%edi, %ecx
               	orl	%edx, %ecx
               	movq	%rax, %r10
               	shlq	$0x35, %r10
               	sarq	$0x35, %r10
               	andl	$0x7ff, %r10d           # imm = 0x7FF
               	movl	%esi, %r9d
               	andl	$0xfffff800, %r9d       # imm = 0xFFFFF800
               	orl	%r10d, %r9d
               	andl	%edi, %esi
               	orl	%r9d, %esi
               	andl	$0x1fff, %eax           # imm = 0x1FFF
               	andl	$0xff0007ff, %edx       # imm = 0xFF0007FF
               	shll	$0xb, %eax
               	orl	%eax, %edx
               	andl	%edi, %ecx
               	orl	%edx, %ecx
               	andl	$0xff0007ff, %r9d       # imm = 0xFF0007FF
               	orl	%eax, %r9d
               	andl	%edi, %esi
               	orl	%r9d, %esi
               	movq	(%r11,%r8,8), %rax
               	andq	$0xffffff, %rcx         # imm = 0xFFFFFF
               	shlq	$0x18, %rax
               	orq	%rax, %rcx
               	sarq	$0x18, %rax
               	andq	$0xffffff, %rsi         # imm = 0xFFFFFF
               	shlq	$0x18, %rax
               	orq	%rax, %rsi
               	movq	%rsi, %rax
               	shlq	$0x35, %rax
               	sarq	$0x35, %rax
               	imulq	$0x55555556, %rax, %rdx # imm = 0x55555556
               	sarq	$0x20, %rdx
               	movq	%rdx, %r9
               	shrq	$0x3f, %r9
               	addl	%r9d, %edx
               	leal	(%rdx,%rdx,2), %edx
               	subl	%edx, %eax
               	andl	$0x7ff, %eax            # imm = 0x7FF
               	movl	%esi, %r10d
               	andl	$0xfffff800, %r10d      # imm = 0xFFFFF800
               	orl	%eax, %r10d
               	andq	%rdi, %rsi
               	movl	%r10d, %r9d
               	orq	%r9, %rsi
               	movq	%rcx, %rax
               	shlq	$0x35, %rax
               	sarq	$0x35, %rax
               	movslq	0x98(%rsp), %r11
               	cqto
               	idivq	%r11
               	andl	$0x7ff, %edx            # imm = 0x7FF
               	movl	%ecx, %r11d
               	andl	$0xfffff800, %r11d      # imm = 0xFFFFF800
               	orl	%edx, %r11d
               	andq	%rdi, %rcx
               	movl	%r11d, %eax
               	orq	%rax, %rcx
               	sarq	$0xb, %r9
               	andq	$0x1fff, %r9            # imm = 0x1FFF
               	imulq	$0x55555556, %r9, %rdx  # imm = 0x55555556
               	shrq	$0x20, %rdx
               	leal	(%rdx,%rdx,2), %edx
               	subl	%edx, %r9d
               	andl	$0xff0007ff, %r10d      # imm = 0xFF0007FF
               	shll	$0xb, %r9d
               	orl	%r9d, %r10d
               	andq	%rdi, %rsi
               	movl	%r10d, %edx
               	orq	%rdx, %rsi
               	sarq	$0xb, %rax
               	andq	$0x1fff, %rax           # imm = 0x1FFF
               	movslq	0x98(%rsp), %r9
               	cqto
               	idivq	%r9
               	andl	$0xff0007ff, %r11d      # imm = 0xFF0007FF
               	shll	$0xb, %edx
               	orl	%edx, %r11d
               	andq	%rdi, %rcx
               	movl	%r11d, %eax
               	orq	%rax, %rcx
               	movq	%rsi, %r9
               	sarq	$0x18, %r9
               	shlq	$0x18, %r9
               	sarq	$0x18, %r9
               	movq	%r9, %rax
               	imulq	%rbx
               	movq	%rdx, %rax
               	shrq	$0x3f, %rax
               	addq	%rdx, %rax
               	leaq	(%rax,%rax,2), %rax
               	subq	%rax, %r9
               	andq	$0xffffff, %rsi         # imm = 0xFFFFFF
               	shlq	$0x18, %r9
               	orq	%r9, %rsi
               	movq	%rcx, %rax
               	sarq	$0x18, %rax
               	shlq	$0x18, %rax
               	sarq	$0x18, %rax
               	movslq	0x98(%rsp), %r9
               	cqto
               	idivq	%r9
               	andq	$0xffffff, %rcx         # imm = 0xFFFFFF
               	shlq	$0x18, %rdx
               	orq	%rdx, %rcx
               	movq	%rsi, %rax
               	shlq	$0x35, %rax
               	sarq	$0x35, %rax
               	movq	%rcx, %rdx
               	shlq	$0x35, %rdx
               	sarq	$0x35, %rdx
               	nop
               	cmpl	%edx, %eax
               	jne	<addr>
               	movl	%esi, %eax
               	sarq	$0xb, %rax
               	andl	$0x1fff, %eax           # imm = 0x1FFF
               	movl	%ecx, %edx
               	sarq	$0xb, %rdx
               	andl	$0x1fff, %edx           # imm = 0x1FFF
               	cmpl	%edx, %eax
               	jne	<addr>
               	movq	%rsi, %rax
               	sarq	$0x18, %rax
               	shlq	$0x18, %rax
               	sarq	$0x18, %rax
               	movq	%rcx, %rdx
               	sarq	$0x18, %rdx
               	shlq	$0x18, %rdx
               	sarq	$0x18, %rdx
               	nopl	(%rax)
               	cmpq	%rdx, %rax
               	jne	<addr>
               	incq	%r8
               	cmpl	$0x18, %r8d
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	addq	$0xa0, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	jmp	<addr>
               	movl	<rip>, %eax # <addr>
               	jmp	<addr>
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	jmp	<addr>
               	movl	<rip>, %eax # <addr>
               	jmp	<addr>
               	movl	<rip>, %eax # <addr>
               	jmp	<addr>
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	jmp	<addr>
               	movl	<rip>, %eax # <addr>
               	jmp	<addr>
