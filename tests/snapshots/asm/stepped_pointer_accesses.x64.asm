
stepped_pointer_accesses.x64:	file format elf64-x86-64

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

<sum_u8>:
               	xorl	%eax, %eax
               	subq	$0x1, %rsi
               	jb	<addr>
               	leaq	(%rax,%rax,2), %rax
               	incq	%rdi
               	movzbq	-0x1(%rdi), %rcx
               	addq	%rcx, %rax
               	subq	$0x1, %rsi
               	jae	<addr>
               	retq

<sum_u8_ref>:
               	subq	$0x18, %rsp
               	xorl	%eax, %eax
               	movq	%rax, 0x8(%rsp)
               	jmp	<addr>
               	leaq	(%rax,%rax,2), %rax
               	movq	0x8(%rsp), %rcx
               	movzbq	(%rdi,%rcx), %rcx
               	addq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	incq	%rcx
               	movq	%rcx, 0x8(%rsp)
               	movq	0x8(%rsp), %rcx
               	cmpq	%rsi, %rcx
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<sum_i8>:
               	xorl	%eax, %eax
               	subq	$0x1, %rsi
               	jb	<addr>
               	leaq	(%rax,%rax,2), %rax
               	incq	%rdi
               	movsbq	-0x1(%rdi), %rcx
               	addq	%rcx, %rax
               	subq	$0x1, %rsi
               	jae	<addr>
               	retq

<sum_i8_ref>:
               	subq	$0x18, %rsp
               	xorl	%eax, %eax
               	movq	%rax, 0x8(%rsp)
               	jmp	<addr>
               	leaq	(%rax,%rax,2), %rax
               	movq	0x8(%rsp), %rcx
               	movsbq	(%rdi,%rcx), %rcx
               	addq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	incq	%rcx
               	movq	%rcx, 0x8(%rsp)
               	movq	0x8(%rsp), %rcx
               	cmpq	%rsi, %rcx
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<sum_u16>:
               	xorl	%eax, %eax
               	subq	$0x1, %rsi
               	jb	<addr>
               	leaq	(%rax,%rax,2), %rax
               	addq	$0x2, %rdi
               	movzwq	-0x2(%rdi), %rcx
               	addq	%rcx, %rax
               	subq	$0x1, %rsi
               	jae	<addr>
               	retq

<sum_u16_ref>:
               	subq	$0x18, %rsp
               	xorl	%eax, %eax
               	movq	%rax, 0x8(%rsp)
               	jmp	<addr>
               	leaq	(%rax,%rax,2), %rax
               	movq	0x8(%rsp), %rcx
               	movzwq	(%rdi,%rcx,2), %rcx
               	addq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	incq	%rcx
               	movq	%rcx, 0x8(%rsp)
               	movq	0x8(%rsp), %rcx
               	cmpq	%rsi, %rcx
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<sum_i16>:
               	xorl	%eax, %eax
               	subq	$0x1, %rsi
               	jb	<addr>
               	leaq	(%rax,%rax,2), %rax
               	addq	$0x2, %rdi
               	movswq	-0x2(%rdi), %rcx
               	addq	%rcx, %rax
               	subq	$0x1, %rsi
               	jae	<addr>
               	retq

<sum_i16_ref>:
               	subq	$0x18, %rsp
               	xorl	%eax, %eax
               	movq	%rax, 0x8(%rsp)
               	jmp	<addr>
               	leaq	(%rax,%rax,2), %rax
               	movq	0x8(%rsp), %rcx
               	movswq	(%rdi,%rcx,2), %rcx
               	addq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	incq	%rcx
               	movq	%rcx, 0x8(%rsp)
               	movq	0x8(%rsp), %rcx
               	cmpq	%rsi, %rcx
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<sum_u32>:
               	xorl	%eax, %eax
               	subq	$0x1, %rsi
               	jb	<addr>
               	leaq	(%rax,%rax,2), %rax
               	addq	$0x4, %rdi
               	movl	-0x4(%rdi), %ecx
               	addq	%rcx, %rax
               	subq	$0x1, %rsi
               	jae	<addr>
               	retq

<sum_u32_ref>:
               	subq	$0x18, %rsp
               	xorl	%eax, %eax
               	movq	%rax, 0x8(%rsp)
               	jmp	<addr>
               	leaq	(%rax,%rax,2), %rax
               	movq	0x8(%rsp), %rcx
               	movl	(%rdi,%rcx,4), %ecx
               	addq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	incq	%rcx
               	movq	%rcx, 0x8(%rsp)
               	movq	0x8(%rsp), %rcx
               	cmpq	%rsi, %rcx
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<sum_i32>:
               	xorl	%eax, %eax
               	subq	$0x1, %rsi
               	jb	<addr>
               	leaq	(%rax,%rax,2), %rax
               	addq	$0x4, %rdi
               	movslq	-0x4(%rdi), %rcx
               	addq	%rcx, %rax
               	subq	$0x1, %rsi
               	jae	<addr>
               	retq

<sum_i32_ref>:
               	subq	$0x18, %rsp
               	xorl	%eax, %eax
               	movq	%rax, 0x8(%rsp)
               	jmp	<addr>
               	leaq	(%rax,%rax,2), %rax
               	movq	0x8(%rsp), %rcx
               	movslq	(%rdi,%rcx,4), %rcx
               	addq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	incq	%rcx
               	movq	%rcx, 0x8(%rsp)
               	movq	0x8(%rsp), %rcx
               	cmpq	%rsi, %rcx
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<sum_u64>:
               	xorl	%eax, %eax
               	subq	$0x1, %rsi
               	jb	<addr>
               	leaq	(%rax,%rax,2), %rax
               	addq	$0x8, %rdi
               	addq	-0x8(%rdi), %rax
               	subq	$0x1, %rsi
               	jae	<addr>
               	retq

<sum_u64_ref>:
               	subq	$0x18, %rsp
               	xorl	%eax, %eax
               	movq	%rax, 0x8(%rsp)
               	jmp	<addr>
               	leaq	(%rax,%rax,2), %rax
               	movq	0x8(%rsp), %rcx
               	addq	(%rdi,%rcx,8), %rax
               	movq	0x8(%rsp), %rcx
               	incq	%rcx
               	movq	%rcx, 0x8(%rsp)
               	movq	0x8(%rsp), %rcx
               	cmpq	%rsi, %rcx
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<dot>:
               	xorps	%xmm0, %xmm0
               	subq	$0x1, %rdx
               	jb	<addr>
               	addq	$0x8, %rdi
               	movsd	-0x8(%rdi), %xmm1
               	addq	$0x4, %rsi
               	movss	-0x4(%rsi), %xmm2
               	cvtss2sd	%xmm2, %xmm2
               	mulsd	%xmm2, %xmm1
               	addsd	%xmm1, %xmm0
               	subq	$0x1, %rdx
               	jae	<addr>
               	retq

<dot_ref>:
               	subq	$0x18, %rsp
               	movq	$0x0, 0x8(%rsp)
               	xorps	%xmm0, %xmm0
               	jmp	<addr>
               	movq	0x8(%rsp), %rax
               	vmovq	(%rdi,%rax,8), %xmm1
               	movq	0x8(%rsp), %rax
               	movss	(%rsi,%rax,4), %xmm2
               	cvtss2sd	%xmm2, %xmm2
               	mulsd	%xmm2, %xmm1
               	addsd	%xmm1, %xmm0
               	movq	0x8(%rsp), %rax
               	incq	%rax
               	movq	%rax, 0x8(%rsp)
               	movq	0x8(%rsp), %rax
               	cmpq	%rdx, %rax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<fill>:
               	subq	$0x1, %rdx
               	jb	<addr>
               	addq	$0x2, %rdi
               	movw	%cx, %cs:-0x2(%rdi)
               	addq	$0x4, %rsi
               	movl	%ecx, -0x4(%rsi)
               	imull	$0x7, %ecx, %eax
               	leal	0x1(%rax), %ecx
               	subq	$0x1, %rdx
               	jae	<addr>
               	retq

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

<cut>:
               	cmpw	$0x0, (%rdi)
               	je	<addr>
               	addq	$0x2, %rdi
               	movw	$0x0, -0x2(%rdi)
               	movq	%rdi, %rax
               	retq

<reverse>:
               	leaq	(%rsi,%rdx), %rax
               	cmpq	%rsi, %rax
               	je	<addr>
               	incq	%rdi
               	decq	%rax
               	movsbq	(%rax), %rcx
               	movb	%cl, -0x1(%rdi)
               	cmpq	%rsi, %rax
               	jne	<addr>
               	retq

<first_two>:
               	cmpq	$0x1, %rsi
               	je	<addr>
               	movq	$-0x1, %rax
               	retq
               	movq	%rdi, %rax
               	addq	$0x8, %rax
               	movq	-0x8(%rax), %rcx
               	je	<addr>
               	movq	(%rax), %rax
               	addq	%rcx, %rax
               	retq
               	xorl	%eax, %eax
               	retq

<put_back>:
               	cmpl	$0x3, %esi
               	jge	<addr>
               	movq	$-0x1, %rax
               	retq
               	movq	%rdi, %rax
               	subq	$0x4, %rax
               	movl	%esi, (%rax)
               	jne	<addr>
               	xorl	%eax, %eax
               	retq
               	movl	0x4(%rax), %eax
               	addl	%esi, %eax
               	retq

<main>:
               	subq	$0x190, %rsp            # imm = 0x190
               	pushq	%rbx
               	xorl	%eax, %eax
               	movabsq	$-0x61c8864680b583eb, %rsi # imm = 0x9E3779B97F4A7C15
               	movsd	<rip>, %xmm1
               	movsd	<rip>, %xmm2
               	movsd	<rip>, %xmm3
               	movsd	<rip>, %xmm4
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r8 # <addr>
               	leaq	<rip>, %r9 # <addr>
               	leaq	<rip>, %r10 # <addr>
               	leaq	<rip>, %r11 # <addr>
               	leaq	<rip>, %rbx # <addr>
               	imull	$0x25, %eax, %ecx
               	addl	$0xc8, %ecx
               	movb	%cl, (%rdi,%rax)
               	imull	$0x1003, %eax, %ecx     # imm = 0x1003
               	addl	$0x9c40, %ecx           # imm = 0x9C40
               	movw	%cx, (%r8,%rax,2)
               	leaq	0x1(%rax), %rcx
               	imull	$0x9e3779b9, %ecx, %edx # imm = 0x9E3779B9
               	movl	%edx, (%r9,%rax,4)
               	leaq	0x3(%rax), %rdx
               	imulq	%rsi, %rdx
               	movq	%rdx, (%r10,%rax,8)
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rax, %xmm0
               	movapd	%xmm3, %xmm5
               	vfmsub231sd	%xmm1, %xmm0, %xmm5 # xmm5 = (xmm0 * xmm1) - xmm5
               	movsd	%xmm5, (%r11,%rax,8)
               	vfmsub213sd	%xmm4, %xmm2, %xmm0 # xmm0 = (xmm2 * xmm0) - xmm4
               	cvtsd2ss	%xmm0, %xmm0
               	movss	%xmm0, (%rbx,%rax,4)
               	movq	%rcx, %rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x40, %esi
               	callq	<addr>
               	movq	%rax, %rbx
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x40, %esi
               	callq	<addr>
               	cmpq	%rax, %rbx
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	addq	$0x190, %rsp            # imm = 0x190
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x40, %esi
               	callq	<addr>
               	movq	%rax, %rbx
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x40, %esi
               	callq	<addr>
               	cmpq	%rax, %rbx
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	addq	$0x190, %rsp            # imm = 0x190
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x40, %esi
               	callq	<addr>
               	movq	%rax, %rbx
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x40, %esi
               	callq	<addr>
               	cmpq	%rax, %rbx
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	addq	$0x190, %rsp            # imm = 0x190
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x40, %esi
               	callq	<addr>
               	movq	%rax, %rbx
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x40, %esi
               	callq	<addr>
               	cmpq	%rax, %rbx
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	addq	$0x190, %rsp            # imm = 0x190
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x40, %esi
               	callq	<addr>
               	movq	%rax, %rbx
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x40, %esi
               	callq	<addr>
               	cmpq	%rax, %rbx
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%rbx
               	addq	$0x190, %rsp            # imm = 0x190
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x40, %esi
               	callq	<addr>
               	movq	%rax, %rbx
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x40, %esi
               	callq	<addr>
               	cmpq	%rax, %rbx
               	je	<addr>
               	movl	$0x6, %eax
               	popq	%rbx
               	addq	$0x190, %rsp            # imm = 0x190
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x40, %esi
               	callq	<addr>
               	movq	%rax, %rbx
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x40, %esi
               	callq	<addr>
               	cmpq	%rax, %rbx
               	je	<addr>
               	movl	$0x7, %eax
               	popq	%rbx
               	addq	$0x190, %rsp            # imm = 0x190
               	retq
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x40, %edx
               	callq	<addr>
               	movsd	%xmm0, 0x18(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x40, %edx
               	callq	<addr>
               	movsd	0x18(%rsp), %xmm14
               	ucomisd	%xmm0, %xmm14
               	jp	<addr>
               	je	<addr>
               	movl	$0x8, %eax
               	popq	%rbx
               	addq	$0x190, %rsp            # imm = 0x190
               	retq
               	leaq	<rip>, %rdi # <addr>
               	xorl	%esi, %esi
               	callq	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x9, %eax
               	popq	%rbx
               	addq	$0x190, %rsp            # imm = 0x190
               	retq
               	leaq	0xf0(%rsp), %rbx
               	movq	%rbx, %rsi
               	leaq	0xa0(%rsp), %rdi
               	movl	$0x28, %edx
               	movl	$0x5, %ecx
               	callq	<addr>
               	movl	$0x5, %ecx
               	xorl	%eax, %eax
               	movzwq	0xa0(%rsp,%rax,2), %rdx
               	movl	%ecx, %esi
               	andl	$0xffff, %esi           # imm = 0xFFFF
               	cmpl	%esi, %edx
               	jne	<addr>
               	cmpl	%ecx, 0xf0(%rsp,%rax,4)
               	jne	<addr>
               	imull	$0x7, %ecx, %ecx
               	incl	%ecx
               	incq	%rax
               	cmpl	$0x28, %eax
               	jl	<addr>
               	leaq	0x40(%rsp), %rax
               	movl	$0x80018000, 0x40(%rsp) # imm = 0x80018000
               	movl	$0x80038002, 0x44(%rsp) # imm = 0x80038002
               	movl	$0x80058004, 0x48(%rsp) # imm = 0x80058004
               	movl	$0x80078006, 0x4c(%rsp) # imm = 0x80078006
               	movl	$0x80098008, 0x50(%rsp) # imm = 0x80098008
               	movl	$0x800b800a, 0x54(%rsp) # imm = 0x800B800A
               	leaq	0x2(%rax), %rdi
               	movl	$0xa, %esi
               	callq	<addr>
               	leaq	0x40(%rsp), %rax
               	cmpw	$0x0, 0x42(%rsp)
               	je	<addr>
               	movl	$0xc, %eax
               	popq	%rbx
               	addq	$0x190, %rsp            # imm = 0x190
               	retq
               	cmpw	$0x0, 0x44(%rsp)
               	jne	<addr>
               	cmpw	$0x0, 0x46(%rsp)
               	jne	<addr>
               	cmpw	$0x0, 0x48(%rsp)
               	jne	<addr>
               	cmpw	$0x0, 0x4a(%rsp)
               	jne	<addr>
               	cmpw	$0x0, 0x4c(%rsp)
               	jne	<addr>
               	cmpw	$0x0, 0x4e(%rsp)
               	jne	<addr>
               	cmpw	$0x0, 0x50(%rsp)
               	jne	<addr>
               	cmpw	$0x0, 0x52(%rsp)
               	jne	<addr>
               	cmpw	$0x0, 0x54(%rsp)
               	jne	<addr>
               	cmpw	$0x8000, 0x40(%rsp)     # imm = 0x8000
               	jne	<addr>
               	cmpw	$0x800b, 0x56(%rsp)     # imm = 0x800B
               	je	<addr>
               	movl	$0xd, %eax
               	popq	%rbx
               	addq	$0x190, %rsp            # imm = 0x190
               	retq
               	movw	$0x7, 0x46(%rsp)
               	leaq	0x6(%rax), %rdi
               	callq	<addr>
               	leaq	0x40(%rsp), %rcx
               	leaq	0x8(%rcx), %rdx
               	cmpq	%rdx, %rax
               	jne	<addr>
               	cmpw	$0x0, 0x46(%rsp)
               	jne	<addr>
               	leaq	0x6(%rcx), %rdi
               	callq	<addr>
               	leaq	0x40(%rsp), %rcx
               	addq	$0x6, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0xe, %eax
               	popq	%rbx
               	addq	$0x190, %rsp            # imm = 0x190
               	retq
               	leaq	0x30(%rsp), %rdi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	movl	$0x1, %esi
               	callq	<addr>
               	cmpq	$0x2a, %rax
               	jne	<addr>
               	leaq	0x30(%rsp), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	cmpq	$-0x1, %rax
               	je	<addr>
               	movl	$0xf, %eax
               	popq	%rbx
               	addq	$0x190, %rsp            # imm = 0x190
               	retq
               	leaq	0x28(%rsp), %rax
               	leaq	<rip>, %rcx
               	movq	(%rcx), %r10
               	movq	%r10, (%rax)
               	leaq	0x4(%rax), %rdi
               	movl	$0xc, %esi
               	callq	<addr>
               	cmpl	$0x2a, %eax
               	jne	<addr>
               	leaq	0x28(%rsp), %rax
               	leaq	0x4(%rax), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	cmpl	$-0x1, %eax
               	je	<addr>
               	movl	$0x10, %eax
               	popq	%rbx
               	addq	$0x190, %rsp            # imm = 0x190
               	retq
               	leaq	0x78(%rsp), %rbx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rbx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rbx)
               	movzbq	0x20(%rax), %r10
               	movb	%r10b, 0x20(%rbx)
               	movq	%rbx, %rsi
               	leaq	0x58(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	xorl	%eax, %eax
               	movsbq	0x58(%rsp,%rax), %rdx
               	movl	$0x1f, %ecx
               	subq	%rax, %rcx
               	movsbq	0x78(%rsp,%rcx), %rcx
               	cmpl	%ecx, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	addq	$0x190, %rsp            # imm = 0x190
               	retq
               	movl	$0xb, %eax
               	popq	%rbx
               	addq	$0x190, %rsp            # imm = 0x190
               	retq
               	movl	$0xa, %eax
               	popq	%rbx
               	addq	$0x190, %rsp            # imm = 0x190
               	retq
